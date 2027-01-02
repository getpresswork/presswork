//! The corrections of the recognized text of the scans in the library (D530).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::live::{ServerMessage, TEXT_FIX_PROTOCOL};
use presswork_api::{ApiError, NewTextFix, Permission, TextFix};
use presswork_domain::Action;
use presswork_ocr::{Fix, fixed};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::access::{self, authorize, internal};
use crate::http::{Caller, HttpError};
use crate::library;
use crate::routes::AppState;

const MAX_WORDS: usize = 1_000;
const WORDS: &str = "The old words need 1 to 1000 characters, and the new words 1000 or fewer.";
const PAGE: &str = "The page number or the place of the words is not valid.";

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/editions/{id}/text-fixes",
        get(list_text_fixes).post(fix_text),
    )
}

#[utoipa::path(
    get,
    path = "/api/v1/editions/{id}/text-fixes",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the edition.")),
    responses(
        (status = 200, description = "The corrections of the recognized text, in the sequence of the pages.", body = [TextFix]),
        (status = 404, description = "The edition does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn list_text_fixes(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<TextFix>>, HttpError> {
    may_read(&state, id, signed.user_id).await?;
    Ok(Json(list(&state.database, id).await.map_err(internal)?))
}

#[utoipa::path(
    post,
    path = "/api/v1/editions/{id}/text-fixes",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the edition.")),
    request_body = NewTextFix,
    responses(
        (status = 204, description = "The page has the new words. They replace the earlier corrections of the same letters. Without new words, the recognized words come back."),
        (status = 400, description = "A value is not valid.", body = ApiError),
        (status = 404, description = "The edition does not exist for this user, or it has no file.", body = ApiError)
    )
)]
pub(crate) async fn fix_text(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(new): Json<NewTextFix>,
) -> Result<StatusCode, HttpError> {
    let (organization, work) = may_read(&state, id, signed.user_id).await?;
    let (page, place) = check(&new).map_err(|problem| HttpError::Invalid(problem.to_owned()))?;
    let fix = Change {
        page,
        place,
        was: new.was.replace('\0', ""),
        words: new.words.map(|words| words.replace('\0', "")),
    };
    let is_changed = change(&state.database, id, signed.user_id, &fix)
        .await
        .map_err(internal)?;
    if !is_changed {
        return Err(HttpError::NotFound);
    }
    state
        .library
        .index_edition(&state.database, (organization, work, id))
        .await?;
    let message = ServerMessage::TextFixesChanged { edition: id };
    let readers = Some(Permission::UseLibrary);
    access::tell_organization(&state, organization, readers, TEXT_FIX_PROTOCOL, &message).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Returns the organization and the work of the edition.
async fn may_read(state: &AppState, edition: Uuid, user: Uuid) -> Result<(Uuid, Uuid), HttpError> {
    let (organization, work) = library::edition_owner(&state.database, edition)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(state, organization, user, Action::ReadLibrary).await?;
    Ok((organization, work))
}

fn check(new: &NewTextFix) -> Result<(i32, i32), &'static str> {
    let length = new.was.chars().count();
    let new_length = new.words.as_ref().map_or(0, |words| words.chars().count());
    if length == 0 || length > MAX_WORDS || new_length > MAX_WORDS {
        return Err(WORDS);
    }
    let number = |number: u32| i32::try_from(number).map_err(|_| PAGE);
    if new.page == 0 {
        return Err(PAGE);
    }
    Ok((number(new.page)?, number(new.start)?))
}

#[derive(Debug)]
pub(crate) struct Change {
    pub(crate) page: i32,
    pub(crate) place: i32,
    pub(crate) was: String,
    pub(crate) words: Option<String>,
}

type Row = (i32, i32, String, String, Option<Uuid>, String, SqlTimestamp);

async fn list(pool: &PgPool, edition: Uuid) -> Result<Vec<TextFix>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT text_fixes.page, text_fixes.place, text_fixes.was, text_fixes.words, \
         text_fixes.author_id, COALESCE(users.name, ''), text_fixes.created_at FROM text_fixes \
         JOIN library_files ON library_files.id = text_fixes.file_id \
         LEFT JOIN users ON users.id = text_fixes.author_id \
         WHERE library_files.edition_id = $1 ORDER BY text_fixes.page, text_fixes.place, text_fixes.id",
    )
    .bind(edition)
    .fetch_all(pool)
    .await?;
    let fix = |(page, place, was, words, author_id, author_name, created): Row| TextFix {
        page: u32::try_from(page).unwrap_or(1),
        start: u32::try_from(place).unwrap_or_default(),
        was,
        words,
        author_id,
        author_name,
        created_at: created.to_jiff(),
    };
    Ok(rows.into_iter().map(fix).collect())
}

/// Returns false if the edition has no file.
pub(crate) async fn change(
    pool: &PgPool,
    edition: Uuid,
    user: Uuid,
    fix: &Change,
) -> Result<bool, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    // Two changes of one file must not read the same old text.
    let file: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM library_files WHERE edition_id = $1 FOR UPDATE")
            .bind(edition)
            .fetch_optional(&mut *transaction)
            .await?;
    let Some(file) = file else {
        return Ok(false);
    };
    sqlx::query(
        "DELETE FROM text_fixes WHERE file_id = $1 AND page = $2 \
         AND place < $3 + octet_length($4) AND $3 < place + octet_length(was)",
    )
    .bind(file)
    .bind(fix.page)
    .bind(fix.place)
    .bind(&fix.was)
    .execute(&mut *transaction)
    .await?;
    if let Some(words) = &fix.words {
        sqlx::query(
            "INSERT INTO text_fixes (id, file_id, page, place, was, words, author_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(Uuid::now_v7())
        .bind(file)
        .bind(fix.page)
        .bind(fix.place)
        .bind(&fix.was)
        .bind(words)
        .bind(user)
        .execute(&mut *transaction)
        .await?;
    }
    fix_page(&mut transaction, file, fix.page).await?;
    transaction.commit().await?;
    Ok(true)
}

/// Writes the text that the search uses. The server does not have the text of a page that only a
/// person's own computer recognized.
async fn fix_page(connection: &mut PgConnection, file: Uuid, page: i32) -> Result<(), sqlx::Error> {
    let recognized: Option<String> = sqlx::query_scalar(
        "SELECT COALESCE(recognized, text) FROM library_pages WHERE file_id = $1 AND number = $2",
    )
    .bind(file)
    .bind(page)
    .fetch_optional(&mut *connection)
    .await?;
    let Some(recognized) = recognized else {
        return Ok(());
    };
    let fixes = of_page(connection, file, page).await?;
    let text = fixed(&recognized, &fixes);
    sqlx::query(
        "UPDATE library_pages SET text = $3, recognized = $4 WHERE file_id = $1 AND number = $2",
    )
    .bind(file)
    .bind(page)
    .bind(&text)
    .bind((!fixes.is_empty()).then_some(recognized))
    .execute(connection)
    .await?;
    Ok(())
}

async fn of_page(
    connection: &mut PgConnection,
    file: Uuid,
    page: i32,
) -> Result<Vec<Fix>, sqlx::Error> {
    let rows: Vec<(i32, String, String)> = sqlx::query_as(
        "SELECT place, was, words FROM text_fixes WHERE file_id = $1 AND page = $2 ORDER BY id",
    )
    .bind(file)
    .bind(page)
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(as_fix).collect())
}

fn as_fix((place, was, words): (i32, String, String)) -> Fix {
    Fix {
        start: usize::try_from(place).unwrap_or_default(),
        was,
        words,
    }
}

/// Puts the corrections into pages that the server read again. The list has the recognized text
/// of each page that changed.
pub(crate) async fn fix_pages(
    connection: &mut PgConnection,
    file: Uuid,
    pages: &mut [String],
) -> Result<Vec<Option<String>>, sqlx::Error> {
    let rows: Vec<(i32, i32, String, String)> = sqlx::query_as(
        "SELECT page, place, was, words FROM text_fixes WHERE file_id = $1 ORDER BY page, id",
    )
    .bind(file)
    .fetch_all(connection)
    .await?;
    let mut recognized = vec![None; pages.len()];
    for of_page in rows.chunk_by(|one, other| one.0 == other.0) {
        let place = of_page
            .first()
            .and_then(|(number, ..)| usize::try_from(number - 1).ok());
        let Some((place, page)) = place.and_then(|place| Some((place, pages.get_mut(place)?)))
        else {
            continue;
        };
        let fixes: Vec<Fix> = of_page
            .iter()
            .map(|(_, place, was, words)| as_fix((*place, was.clone(), words.clone())))
            .collect();
        let text = fixed(page, &fixes);
        recognized[place] = Some(std::mem::replace(page, text));
    }
    Ok(recognized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new(page: u32, start: u32, was: &str, words: Option<&str>) -> NewTextFix {
        NewTextFix {
            page,
            start,
            was: was.to_owned(),
            words: words.map(str::to_owned),
        }
    }

    #[test]
    fn only_complete_words_on_a_page_pass_the_check() {
        assert_eq!(check(&new(2, 7, "rnelted", Some("melted"))), Ok((2, 7)));
        assert_eq!(check(&new(1, 0, "|", Some(""))), Ok((1, 0)));
        assert_eq!(check(&new(1, 0, "|", None)), Ok((1, 0)));
        assert!(check(&new(0, 0, "rnelted", None)).is_err());
        assert!(check(&new(1, 0, "", Some("melted"))).is_err());
        assert!(check(&new(1, u32::MAX, "rnelted", None)).is_err());
        let long = "a".repeat(MAX_WORDS + 1);
        assert!(check(&new(1, 0, &long, None)).is_err());
        assert!(check(&new(1, 0, "a", Some(&long))).is_err());
    }
}
