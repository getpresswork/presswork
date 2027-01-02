//! The ISBNs of an organization, and the books that have them (D532).

use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{
    AddedIsbns, ApiError, AuditAction, IsbnBook, IsbnForm, IsbnList, IsbnMark, ListedIsbn,
    MAX_ISBN_LIST_BYTES, MAX_ISBN_TITLE, MAX_ISBNS, NewIsbns, ProjectIsbns, TakeIsbn,
};
use presswork_domain::Action;
use presswork_trade::{Isbn, read_numbers};
use serde::Deserialize;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::access::{authorize, authorize_project, internal};
use crate::http::{Caller, HttpError};
use crate::routes::{AppState, note};

/// The numbers in one answer.
const PART: i64 = 200;
const MAX_NUMBER: usize = 40;
const COLUMNS: &str = "isbns.digits, isbns.number, \
     COALESCE(all_projects.name, isbns.title) AS title, isbns.form, isbns.project_id, \
     isbns.taken_by, COALESCE(users.name, '') AS person, isbns.taken_at";
const TABLES: &str = "isbns LEFT JOIN all_projects ON all_projects.id = isbns.project_id \
     LEFT JOIN users ON users.id = isbns.taken_by";

/// The words of a search are $2, and its digits are $3.
const SEARCH: &str = "($2 = '' OR position($3 IN isbns.digits) > 0 \
    OR position(lower($2) IN lower(COALESCE(all_projects.name, isbns.title))) > 0)";

pub(crate) fn routes() -> Router<AppState> {
    let numbers = "/api/v1/organizations/{id}/isbns";
    Router::new()
        .route(
            numbers,
            get(list_isbns)
                .post(add_isbns)
                .layer(DefaultBodyLimit::max(2 * MAX_ISBN_LIST_BYTES)),
        )
        .route(
            "/api/v1/organizations/{id}/isbns/{digits}",
            delete(remove_isbn).put(mark_isbn),
        )
        .route(
            "/api/v1/organizations/{id}/isbns/{digits}/free",
            post(free_isbn),
        )
        .route(
            "/api/v1/projects/{id}/isbns",
            get(list_project_isbns).post(take_isbn),
        )
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct ListQuery {
    #[serde(default)]
    taken: bool,
    #[serde(default)]
    words: String,
    #[serde(default)]
    skip: u32,
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/isbns",
    tag = "administration",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("taken" = Option<bool>, Query, description = "With true, the numbers that a book has, newest first. Without it, the free numbers in sequence."),
        ("words" = Option<String>, Query, description = "Only the numbers with these digits, or the books with these words in the title."),
        ("skip" = Option<u32>, Query, description = "The count of the numbers that the client already has.")
    ),
    responses(
        (status = 200, description = "A part of the list with at most 200 numbers.", body = IsbnList),
        (status = 403, description = "Only administrators see the list.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn list_isbns(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Query(query): Query<ListQuery>,
) -> Result<Json<IsbnList>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageProjects).await?;
    let list = list(&state.database, id, &query).await.map_err(internal)?;
    Ok(Json(list))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/isbns",
    tag = "administration",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = NewIsbns,
    responses(
        (status = 200, description = "The organization has the numbers. First digits stand for all numbers after them.", body = AddedIsbns),
        (status = 400, description = "The text contains no ISBN, a wrong one, or too many.", body = ApiError),
        (status = 403, description = "Only administrators add numbers.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn add_isbns(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(new): Json<NewIsbns>,
) -> Result<Json<AddedIsbns>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageProjects).await?;
    if new.text.len() > MAX_ISBN_LIST_BYTES {
        return Err(HttpError::Invalid("The list is larger than 1 MiB.".into()));
    }
    let numbers = read_numbers(&new.text)
        .map_err(|error| HttpError::Invalid(format!("The list is not correct: {error}.")))?;
    let added = add(&state.database, id, &numbers)
        .await
        .map_err(internal)?
        .ok_or_else(|| {
            HttpError::Invalid(format!("An organization has at most {MAX_ISBNS} ISBNs."))
        })?;
    if added.added > 0 {
        let count = added.added.to_string();
        let actor = Some(signed.user_id);
        note(&state, id, actor, AuditAction::IsbnsAdded, &count, "").await;
    }
    Ok(Json(added))
}

#[utoipa::path(
    delete,
    path = "/api/v1/organizations/{id}/isbns/{digits}",
    tag = "administration",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("digits" = String, Path, description = "The 13 digits of the number.")
    ),
    responses(
        (status = 204, description = "The number is not in the list."),
        (status = 403, description = "Only administrators remove numbers.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization, or the list does not have the number.", body = ApiError),
        (status = 409, description = "A book has the number.", body = ApiError)
    )
)]
pub(crate) async fn remove_isbn(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, digits)): Path<(Uuid, String)>,
) -> Result<StatusCode, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageProjects).await?;
    let number = remove(&state.database, id, &digits)
        .await
        .map_err(problem)?;
    let actor = Some(signed.user_id);
    note(&state, id, actor, AuditAction::IsbnRemoved, &number, "").await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    path = "/api/v1/organizations/{id}/isbns/{digits}",
    tag = "administration",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("digits" = String, Path, description = "The 13 digits of the number.")
    ),
    request_body = IsbnMark,
    responses(
        (status = 200, description = "A book outside Presswork has the number.", body = ListedIsbn),
        (status = 400, description = "The title is empty or too long.", body = ApiError),
        (status = 403, description = "Only administrators mark numbers.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization, or the list does not have the number.", body = ApiError),
        (status = 409, description = "A book already has the number.", body = ApiError)
    )
)]
pub(crate) async fn mark_isbn(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, digits)): Path<(Uuid, String)>,
    Json(mark): Json<IsbnMark>,
) -> Result<Json<ListedIsbn>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageProjects).await?;
    let title = mark.title.replace('\0', "");
    let title = title.trim();
    if title.is_empty() || title.chars().count() > MAX_ISBN_TITLE {
        return Err(HttpError::Invalid(format!(
            "The title needs 1 to {MAX_ISBN_TITLE} characters."
        )));
    }
    let book = Book {
        title,
        form: mark.form,
        project: None,
        person: signed.user_id,
    };
    let mut connection = state.database.acquire().await.map_err(internal)?;
    let taken = take_number(&mut connection, id, &digits, &book)
        .await
        .map_err(problem)?;
    drop(connection);
    tell_taken(&state, id, signed.user_id, &taken).await;
    Ok(Json(taken))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/isbns/{digits}/free",
    tag = "administration",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("digits" = String, Path, description = "The 13 digits of the number.")
    ),
    responses(
        (status = 204, description = "The number is free, for example after a mistake. The book keeps the number in its files."),
        (status = 403, description = "Only administrators make a number free.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization, or no book has the number.", body = ApiError)
    )
)]
pub(crate) async fn free_isbn(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, digits)): Path<(Uuid, String)>,
) -> Result<StatusCode, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageProjects).await?;
    let (number, title) = free(&state.database, id, &digits)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    let actor = Some(signed.user_id);
    note(&state, id, actor, AuditAction::IsbnFreed, &number, &title).await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/projects/{id}/isbns",
    tag = "projects",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    responses(
        (status = 200, description = "The numbers of the book, newest first, and the count of the free ones.", body = ProjectIsbns),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn list_project_isbns(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<ProjectIsbns>, HttpError> {
    let action = Action::ReadProjects;
    let organization = authorize_project(&state, id, signed.user_id, action).await?;
    let isbns = of_project(&state.database, organization, id)
        .await
        .map_err(internal)?;
    Ok(Json(isbns))
}

#[utoipa::path(
    post,
    path = "/api/v1/projects/{id}/isbns",
    tag = "projects",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    request_body = TakeIsbn,
    responses(
        (status = 200, description = "The book has this number, and no other book gets it.", body = ListedIsbn),
        (status = 403, description = "The user cannot edit the book.", body = ApiError),
        (status = 404, description = "The project does not exist for this user, or the list does not have the number of the request.", body = ApiError),
        (status = 409, description = "No number is free, or a different book has the number of the request.", body = ApiError)
    )
)]
pub(crate) async fn take_isbn(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<TakeIsbn>,
) -> Result<Json<ListedIsbn>, HttpError> {
    let action = Action::EditDocuments;
    let organization = authorize_project(&state, id, signed.user_id, action).await?;
    let taken = take(&state.database, id, signed.user_id, &request)
        .await
        .map_err(problem)?;
    if let Taken::Now(isbn) = &taken {
        tell_taken(&state, organization, signed.user_id, isbn).await;
    }
    let (Taken::Now(isbn) | Taken::Before(isbn)) = taken;
    Ok(Json(isbn))
}

async fn tell_taken(state: &AppState, organization: Uuid, person: Uuid, isbn: &ListedIsbn) {
    let title = isbn.book.as_ref().map_or("", |book| book.title.as_str());
    let (actor, action) = (Some(person), AuditAction::IsbnTaken);
    note(state, organization, actor, action, &isbn.number, title).await;
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum IsbnError {
    #[error("the list does not have the number")]
    Unknown,
    #[error("a book already has this ISBN")]
    Taken,
    #[error("the organization has no free ISBN")]
    NoneFree,
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

fn problem(error: IsbnError) -> HttpError {
    match error {
        IsbnError::Unknown => HttpError::NotFound,
        IsbnError::Taken => HttpError::Conflict("A different book has this ISBN.".into()),
        IsbnError::NoneFree => HttpError::Conflict("The organization has no free ISBN.".into()),
        IsbnError::Database(error) => internal(error),
    }
}

#[derive(Debug, sqlx::FromRow)]
struct Row {
    digits: String,
    number: String,
    title: Option<String>,
    form: Option<String>,
    project_id: Option<Uuid>,
    taken_by: Option<Uuid>,
    person: String,
    taken_at: Option<SqlTimestamp>,
}

impl From<Row> for ListedIsbn {
    fn from(row: Row) -> Self {
        let form = row.form.as_deref().and_then(IsbnForm::parse);
        let book = match (row.title, form, row.taken_at) {
            (Some(title), Some(form), Some(taken_at)) => Some(IsbnBook {
                title,
                form,
                project_id: row.project_id,
                person_id: row.taken_by,
                person_name: row.person,
                taken_at: taken_at.to_jiff(),
            }),
            _ => None,
        };
        Self {
            digits: row.digits,
            number: row.number,
            book,
        }
    }
}

fn count(rows: i64) -> u32 {
    u32::try_from(rows).unwrap_or_default()
}

pub(crate) async fn list(
    pool: &PgPool,
    organization: Uuid,
    query: &ListQuery,
) -> Result<IsbnList, sqlx::Error> {
    let words = query.words.replace('\0', "");
    let words = words.trim();
    let digits = words.replace(['-', ' '], "");
    let digits = Some(digits)
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()));
    let (free, taken): (i64, i64) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FILTER (WHERE isbns.taken_at IS NULL), count(isbns.taken_at) \
         FROM {TABLES} WHERE isbns.organization_id = $1 AND {SEARCH}"
    )))
    .bind(organization)
    .bind(words)
    .bind(digits.as_deref())
    .fetch_one(pool)
    .await?;
    let sequence = if query.taken {
        "isbns.taken_at DESC, isbns.digits"
    } else {
        "isbns.digits"
    };
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM {TABLES} \
         WHERE isbns.organization_id = $1 AND {SEARCH} AND (isbns.taken_at IS NOT NULL) = $4 \
         ORDER BY {sequence} LIMIT $5 OFFSET $6"
    )))
    .bind(organization)
    .bind(words)
    .bind(digits.as_deref())
    .bind(query.taken)
    .bind(PART + 1)
    .bind(i64::from(query.skip))
    .fetch_all(pool)
    .await?;
    let mut isbns: Vec<ListedIsbn> = rows.into_iter().map(ListedIsbn::from).collect();
    let part = usize::try_from(PART).unwrap_or(usize::MAX);
    let more = isbns.len() > part;
    isbns.truncate(part);
    Ok(IsbnList {
        free: count(free),
        taken: count(taken),
        isbns,
        more,
    })
}

/// Nothing if the organization would have too many numbers.
pub(crate) async fn add(
    pool: &PgPool,
    organization: Uuid,
    numbers: &[Isbn],
) -> Result<Option<AddedIsbns>, sqlx::Error> {
    let digits: Vec<&str> = numbers.iter().map(Isbn::digits).collect();
    let texts: Vec<&str> = numbers
        .iter()
        .map(|isbn| match isbn.text() {
            text if text.len() <= MAX_NUMBER => text,
            _ => isbn.digits(),
        })
        .collect();
    let mut transaction = pool.begin().await?;
    // Two lists at the same time cannot go over the limit together.
    sqlx::query("SELECT FROM organizations WHERE id = $1 FOR NO KEY UPDATE")
        .bind(organization)
        .execute(&mut *transaction)
        .await?;
    let added = sqlx::query(
        "INSERT INTO isbns (organization_id, digits, number) \
         SELECT $1, * FROM UNNEST($2::text[], $3::text[]) ON CONFLICT DO NOTHING",
    )
    .bind(organization)
    .bind(&digits)
    .bind(&texts)
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM isbns WHERE organization_id = $1")
        .bind(organization)
        .fetch_one(&mut *transaction)
        .await?;
    if usize::try_from(count).is_ok_and(|count| count > MAX_ISBNS) {
        transaction.rollback().await?;
        return Ok(None);
    }
    transaction.commit().await?;
    let added = u32::try_from(added).unwrap_or(u32::MAX);
    let all = u32::try_from(numbers.len()).unwrap_or(u32::MAX);
    Ok(Some(AddedIsbns {
        added,
        known: all.saturating_sub(added),
    }))
}

/// Returns the number with its hyphens.
async fn remove(pool: &PgPool, organization: Uuid, digits: &str) -> Result<String, IsbnError> {
    let removed: Option<String> = sqlx::query_scalar(
        "DELETE FROM isbns WHERE organization_id = $1 AND digits = $2 AND taken_at IS NULL \
         RETURNING number",
    )
    .bind(organization)
    .bind(digits)
    .fetch_optional(pool)
    .await?;
    match removed {
        Some(number) => Ok(number),
        None => Err(missing(&mut *pool.acquire().await?, organization, digits).await?),
    }
}

/// The reason why a free number with these digits is not there.
async fn missing(
    connection: &mut PgConnection,
    organization: Uuid,
    digits: &str,
) -> Result<IsbnError, sqlx::Error> {
    let is_known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM isbns WHERE organization_id = $1 AND digits = $2)",
    )
    .bind(organization)
    .bind(digits)
    .fetch_one(connection)
    .await?;
    Ok(if is_known {
        IsbnError::Taken
    } else {
        IsbnError::Unknown
    })
}

/// Returns the number and the title of the book that had it.
async fn free(
    pool: &PgPool,
    organization: Uuid,
    digits: &str,
) -> Result<Option<(String, String)>, sqlx::Error> {
    sqlx::query_as(
        "WITH taken AS (SELECT isbns.digits, COALESCE(all_projects.name, isbns.title) AS title \
         FROM isbns LEFT JOIN all_projects ON all_projects.id = isbns.project_id \
         WHERE isbns.organization_id = $1 AND isbns.digits = $2 AND isbns.taken_at IS NOT NULL) \
         UPDATE isbns SET title = NULL, form = NULL, project_id = NULL, taken_at = NULL, \
         taken_by = NULL FROM taken \
         WHERE isbns.organization_id = $1 AND isbns.digits = taken.digits \
         RETURNING isbns.number, taken.title",
    )
    .bind(organization)
    .bind(digits)
    .fetch_optional(pool)
    .await
}

pub(crate) async fn of_project(
    pool: &PgPool,
    organization: Uuid,
    project: Uuid,
) -> Result<ProjectIsbns, sqlx::Error> {
    let free: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM isbns WHERE organization_id = $1 AND taken_at IS NULL",
    )
    .bind(organization)
    .fetch_one(pool)
    .await?;
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM {TABLES} WHERE isbns.project_id = $1 \
         ORDER BY isbns.taken_at DESC, isbns.digits DESC"
    )))
    .bind(project)
    .fetch_all(pool)
    .await?;
    let isbns = rows.into_iter().map(ListedIsbn::from).collect();
    Ok(ProjectIsbns {
        free: count(free),
        isbns,
    })
}

struct Book<'a> {
    title: &'a str,
    form: IsbnForm,
    project: Option<Uuid>,
    person: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Taken {
    Now(ListedIsbn),
    /// The book already had the number.
    Before(ListedIsbn),
}

pub(crate) async fn take(
    pool: &PgPool,
    project: Uuid,
    person: Uuid,
    request: &TakeIsbn,
) -> Result<Taken, IsbnError> {
    let mut transaction = pool.begin().await?;
    // Two persons who ask for the same book at the same time get one number.
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT organization_id, name FROM all_projects WHERE id = $1 FOR NO KEY UPDATE",
    )
    .bind(project)
    .fetch_optional(&mut *transaction)
    .await?;
    let (organization, title) = row.ok_or(IsbnError::Unknown)?;
    let digits = |number: &str| number.replace(['-', ' '], "");
    let book = Book {
        title: &title,
        form: request.form,
        project: Some(project),
        person,
    };
    let latest = latest(&mut transaction, project, request.form).await?;
    let taken = if let Some(number) = &request.number {
        let wanted = digits(number);
        match of_book(&mut transaction, project, &wanted).await? {
            Some(isbn) => Taken::Before(isbn),
            None => Taken::Now(take_number(&mut transaction, organization, &wanted, &book).await?),
        }
    } else {
        let current = request.current.as_deref().map(digits);
        let unused = latest.filter(|isbn| Some(&isbn.digits) != current.as_ref());
        if let Some(isbn) = unused {
            Taken::Before(isbn)
        } else {
            let next = next_free(&mut transaction, organization).await?;
            Taken::Now(take_number(&mut transaction, organization, &next, &book).await?)
        }
    };
    transaction.commit().await?;
    Ok(taken)
}

/// Locks the number. A number that a different request takes at this moment is not free.
async fn next_free(connection: &mut PgConnection, organization: Uuid) -> Result<String, IsbnError> {
    sqlx::query_scalar(
        "SELECT digits FROM isbns WHERE organization_id = $1 AND taken_at IS NULL \
         ORDER BY digits LIMIT 1 FOR UPDATE SKIP LOCKED",
    )
    .bind(organization)
    .fetch_optional(connection)
    .await?
    .ok_or(IsbnError::NoneFree)
}

async fn latest(
    connection: &mut PgConnection,
    project: Uuid,
    form: IsbnForm,
) -> Result<Option<ListedIsbn>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM {TABLES} WHERE isbns.project_id = $1 AND isbns.form = $2 \
         ORDER BY isbns.taken_at DESC, isbns.digits DESC LIMIT 1"
    )))
    .bind(project)
    .bind(form.as_str())
    .fetch_optional(connection)
    .await?;
    Ok(row.map(ListedIsbn::from))
}

async fn of_book(
    connection: &mut PgConnection,
    project: Uuid,
    digits: &str,
) -> Result<Option<ListedIsbn>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM {TABLES} WHERE isbns.project_id = $1 AND isbns.digits = $2"
    )))
    .bind(project)
    .bind(digits)
    .fetch_optional(connection)
    .await?;
    Ok(row.map(ListedIsbn::from))
}

async fn take_number(
    connection: &mut PgConnection,
    organization: Uuid,
    digits: &str,
    book: &Book<'_>,
) -> Result<ListedIsbn, IsbnError> {
    let changed = sqlx::query(
        "UPDATE isbns SET title = $3, form = $4, project_id = $5, taken_by = $6, \
         taken_at = now() WHERE organization_id = $1 AND digits = $2 AND taken_at IS NULL",
    )
    .bind(organization)
    .bind(digits)
    .bind(book.title)
    .bind(book.form.as_str())
    .bind(book.project)
    .bind(book.person)
    .execute(&mut *connection)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(missing(connection, organization, digits).await?);
    }
    let row: Row = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM {TABLES} WHERE isbns.organization_id = $1 AND isbns.digits = $2"
    )))
    .bind(organization)
    .bind(digits)
    .fetch_one(connection)
    .await?;
    Ok(row.into())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::links::create_organization;
    use crate::testing::{TestDatabase, member, test_database};
    use crate::work::create_project;

    const FIRST: &str = "978-3-16-148410-0";
    const SECOND: &str = "978-3-16-148411-7";

    struct Press {
        database: TestDatabase,
        id: Uuid,
        ann: Uuid,
    }

    impl Press {
        fn pool(&self) -> &PgPool {
            &self.database.pool
        }

        async fn project(&self, name: &str) -> Uuid {
            create_project(self.pool(), self.id, name).await.unwrap().id
        }

        async fn take(&self, project: Uuid, request: &TakeIsbn) -> Result<Taken, IsbnError> {
            take(self.pool(), project, self.ann, request).await
        }

        async fn list(&self, taken: bool, words: &str, skip: u32) -> IsbnList {
            let query = ListQuery {
                taken,
                words: words.to_owned(),
                skip,
            };
            list(self.pool(), self.id, &query).await.unwrap()
        }
    }

    /// An organization with the numbers that the text stands for.
    async fn press(numbers: &str) -> Option<Press> {
        let database = test_database().await?;
        let id = create_organization(&database.pool, "Field Press")
            .await
            .unwrap()
            .id;
        let ann = member(&database.pool, id, "ann@example.com", "Ann").await;
        let numbers = read_numbers(numbers).unwrap();
        add(&database.pool, id, &numbers).await.unwrap().unwrap();
        Some(Press { database, id, ann })
    }

    fn request(form: IsbnForm) -> TakeIsbn {
        TakeIsbn {
            form,
            current: None,
            number: None,
        }
    }

    fn number(taken: Taken) -> String {
        let (Taken::Now(isbn) | Taken::Before(isbn)) = taken;
        isbn.number
    }

    fn numbers(list: &IsbnList) -> Vec<&str> {
        list.isbns.iter().map(|isbn| isbn.number.as_str()).collect()
    }

    #[tokio::test]
    async fn a_book_gets_the_next_free_number() {
        let Some(press) = press("978-3-16-14841").await else {
            return;
        };
        let atlas = press.project("Atlas").await;

        let taken = press.take(atlas, &request(IsbnForm::Print)).await.unwrap();

        let Taken::Now(isbn) = taken else {
            panic!("the number is not new");
        };
        let book = isbn.book.unwrap();
        assert_eq!(isbn.number, FIRST);
        assert_eq!((book.title.as_str(), book.form), ("Atlas", IsbnForm::Print));
        assert_eq!(book.project_id, Some(atlas));
        assert_eq!(book.person_name, "Ann");
        let list = press.list(false, "", 0).await;
        assert_eq!((list.free, list.taken), (9, 1));
        assert_eq!(numbers(&list)[0], SECOND);
    }

    #[tokio::test]
    async fn twenty_books_at_the_same_time_get_different_numbers() {
        let Some(press) = press("978-3-16-1484").await else {
            return;
        };
        let mut books = Vec::new();
        for number in 0..20 {
            books.push(press.project(&format!("Book {number}")).await);
        }

        let form = request(IsbnForm::Print);
        let taken =
            futures::future::join_all(books.iter().map(|book| press.take(*book, &form))).await;

        let taken: HashSet<String> = taken.into_iter().map(|one| number(one.unwrap())).collect();
        assert_eq!(taken.len(), 20);
    }

    #[tokio::test]
    async fn two_persons_of_one_book_get_the_same_number() {
        let Some(press) = press("978-3-16-14841").await else {
            return;
        };
        let atlas = press.project("Atlas").await;
        let form = request(IsbnForm::Print);

        let (one, other) = tokio::join!(press.take(atlas, &form), press.take(atlas, &form));

        assert_eq!(number(one.unwrap()), number(other.unwrap()));
        assert_eq!(press.list(true, "", 0).await.taken, 1);
    }

    #[tokio::test]
    async fn a_new_edition_gets_a_new_number_and_an_unused_one_comes_again() {
        let Some(press) = press("978-3-16-14841").await else {
            return;
        };
        let atlas = press.project("Atlas").await;
        let first = press.take(atlas, &request(IsbnForm::Print)).await.unwrap();
        let first = number(first);

        let again = press.take(atlas, &request(IsbnForm::Print)).await.unwrap();
        let next = TakeIsbn {
            current: Some(first.clone()),
            ..request(IsbnForm::Print)
        };
        let next = press.take(atlas, &next).await.unwrap();
        let ebook = press.take(atlas, &request(IsbnForm::Ebook)).await.unwrap();

        assert!(matches!(&again, Taken::Before(isbn) if isbn.number == first));
        assert!(matches!(&next, Taken::Now(isbn) if isbn.number == SECOND));
        assert!(matches!(ebook, Taken::Now(_)));
        let isbns = of_project(press.pool(), press.id, atlas).await.unwrap();
        assert_eq!((isbns.free, isbns.isbns.len()), (7, 3));
    }

    #[tokio::test]
    async fn a_typed_number_of_the_list_belongs_to_one_book() {
        let Some(press) = press("978-3-16-14841").await else {
            return;
        };
        let (atlas, birds) = (press.project("Atlas").await, press.project("Birds").await);
        let typed = |number: &str| TakeIsbn {
            number: Some(number.to_owned()),
            ..request(IsbnForm::Print)
        };

        let taken = press.take(atlas, &typed("9783161484117")).await.unwrap();
        let again = press.take(atlas, &typed(SECOND)).await.unwrap();
        let other = press.take(birds, &typed(SECOND)).await;
        let unknown = press.take(birds, &typed("978-0-306-40615-7")).await;

        assert!(matches!(&taken, Taken::Now(isbn) if isbn.number == SECOND));
        assert!(matches!(again, Taken::Before(_)));
        assert!(matches!(other, Err(IsbnError::Taken)));
        assert!(matches!(unknown, Err(IsbnError::Unknown)));
    }

    #[tokio::test]
    async fn without_a_free_number_a_book_gets_none() {
        let Some(press) = press(FIRST).await else {
            return;
        };
        let (atlas, birds) = (press.project("Atlas").await, press.project("Birds").await);
        press.take(atlas, &request(IsbnForm::Print)).await.unwrap();

        let none = press.take(birds, &request(IsbnForm::Print)).await;

        assert!(matches!(none, Err(IsbnError::NoneFree)));
    }

    #[tokio::test]
    async fn a_number_stays_taken_when_its_project_goes_away() {
        let Some(press) = press(FIRST).await else {
            return;
        };
        let atlas = press.project("Atlas").await;
        press.take(atlas, &request(IsbnForm::Print)).await.unwrap();

        sqlx::query("DELETE FROM all_projects WHERE id = $1")
            .bind(atlas)
            .execute(press.pool())
            .await
            .unwrap();

        let list = press.list(true, "", 0).await;
        let book = list.isbns[0].book.as_ref().unwrap();
        assert_eq!((book.title.as_str(), book.project_id), ("Atlas", None));
        assert_eq!(list.free, 0);
    }

    #[tokio::test]
    async fn the_list_has_the_name_that_the_project_has_now() {
        let Some(press) = press(FIRST).await else {
            return;
        };
        let atlas = press.project("Atlas").await;
        press.take(atlas, &request(IsbnForm::Print)).await.unwrap();

        crate::work::rename_project(press.pool(), atlas, "Atlas of Birds")
            .await
            .unwrap();

        let list = press.list(true, "birds", 0).await;
        assert_eq!(list.isbns[0].book.as_ref().unwrap().title, "Atlas of Birds");
    }

    #[tokio::test]
    async fn a_known_number_is_not_added_again() {
        let Some(press) = press(FIRST).await else {
            return;
        };
        let all = read_numbers("978-3-16-14841").unwrap();

        let added = add(press.pool(), press.id, &all).await.unwrap();
        let again = add(press.pool(), press.id, &all).await.unwrap();

        assert_eq!(added, Some(AddedIsbns { added: 9, known: 1 }));
        assert_eq!(
            again,
            Some(AddedIsbns {
                added: 0,
                known: 10
            })
        );
    }

    #[tokio::test]
    async fn an_organization_cannot_have_too_many_numbers() {
        let Some(press) = press("978-3-16-14").await else {
            return;
        };
        let more = read_numbers("978-3-17-14841").unwrap();

        assert_eq!(add(press.pool(), press.id, &more).await.unwrap(), None);
        let list = press.list(false, "", 0).await;
        assert_eq!(list.free, 10_000);
    }

    #[tokio::test]
    async fn a_long_list_comes_in_parts_and_has_a_search() {
        let Some(press) = press("978-3-16-148").await else {
            return;
        };

        let first = press.list(false, "", 0).await;
        let last = press.list(false, "", 800).await;
        let found = press.list(false, "978-3-16-14841", 0).await;
        let nothing = press.list(false, "Atlas", 0).await;

        assert_eq!((first.isbns.len(), first.more), (200, true));
        assert_eq!((last.isbns.len(), last.more), (200, false));
        assert_eq!((found.isbns.len(), found.more, found.free), (10, false, 10));
        assert_eq!(nothing.isbns, []);
        assert_eq!((nothing.free, nothing.taken), (0, 0));
    }

    #[tokio::test]
    async fn only_a_free_number_goes_away_and_a_taken_one_can_become_free() {
        let Some(press) = press(FIRST).await else {
            return;
        };
        let atlas = press.project("Atlas").await;
        press.take(atlas, &request(IsbnForm::Print)).await.unwrap();
        let digits = "9783161484100";

        let refused = remove(press.pool(), press.id, digits).await;
        let freed = free(press.pool(), press.id, digits).await.unwrap();
        let again = free(press.pool(), press.id, digits).await.unwrap();
        let removed = remove(press.pool(), press.id, digits).await;
        let unknown = remove(press.pool(), press.id, digits).await;

        assert!(matches!(refused, Err(IsbnError::Taken)));
        assert_eq!(freed, Some((FIRST.to_owned(), "Atlas".to_owned())));
        assert_eq!(again, None);
        assert_eq!(removed.unwrap(), FIRST);
        assert!(matches!(unknown, Err(IsbnError::Unknown)));
    }
}
