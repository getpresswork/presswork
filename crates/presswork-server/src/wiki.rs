//! The wiki of an organization: a tree of pages with live texts (D526).

use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, put};
use axum::{Json, Router};
use jiff::Timestamp;
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::live::{ServerMessage, WIKI_PROTOCOL};
use presswork_api::{
    ApiError, AuditAction, ItemState, ItemStateChange, MAX_PAGE_TITLE_CHARACTERS, NewWikiPage,
    Patch, Permission, Removal, RemovedWikiPage, Rights, WikiMatch, WikiPage, WikiPageChange,
};
use presswork_domain::{Action, allowed};
use serde::Deserialize;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::access::{self, authorize, internal};
use crate::http::{Caller, HttpError};
use crate::references;
use crate::routes::AppState;
use crate::{audit, wiki_words};

const NO_PARENT: &str = "The page above does not exist.";
const LOOP: &str = "A page cannot be below itself.";
const ONLY_DELETED: &str = "A page is active or deleted. It has no archive.";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/organizations/{id}/wiki",
            get(list_wiki_pages).post(create_wiki_page),
        )
        .route("/api/v1/organizations/{id}/wiki/search", get(search_wiki))
        .route("/api/v1/wiki-pages/{id}", patch(change_wiki_page))
        .route("/api/v1/wiki-pages/{id}/state", put(set_wiki_page_state))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/wiki",
    tag = "wiki",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The pages of the wiki in the order of their titles. The text of a page is the live document with the same ID.", body = Vec<WikiPage>),
        (status = 403, description = "The role of the user does not see all projects, so it does not see the wiki.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn list_wiki_pages(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<WikiPage>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadWiki).await?;
    Ok(Json(pages(&state.database, id).await.map_err(internal)?))
}

#[derive(Debug, Deserialize)]
pub(crate) struct WordsQuery {
    q: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/wiki/search",
    tag = "wiki",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("q" = String, Query, description = "The words that the text must have. Capitals and accents make no difference.")
    ),
    responses(
        (status = 200, description = "At most 20 pages whose text has all the words, in the order of their titles. A word only in a title does not count.", body = Vec<WikiMatch>),
        (status = 403, description = "The role of the user does not see the wiki.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn search_wiki(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Query(WordsQuery { q }): Query<WordsQuery>,
) -> Result<Json<Vec<WikiMatch>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadWiki).await?;
    let found = wiki_words::search(&state.database, id, &q).await;
    Ok(Json(found.map_err(internal)?))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/wiki",
    tag = "wiki",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = NewWikiPage,
    responses(
        (status = 201, description = "The new page. Its text is empty.", body = WikiPage),
        (status = 400, description = "The title is not valid, or the page above does not exist.", body = ApiError),
        (status = 403, description = "The role of the user does not see the wiki.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn create_wiki_page(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(new): Json<NewWikiPage>,
) -> Result<(StatusCode, Json<WikiPage>), HttpError> {
    authorize(&state, id, signed.user_id, Action::WriteWiki).await?;
    let title = parse_title(&new.title)?;
    let mut transaction = state.database.begin().await.map_err(internal)?;
    if let Some(parent) = new.parent
        && !is_page_of(&mut transaction, id, parent)
            .await
            .map_err(internal)?
    {
        return Err(HttpError::Invalid(NO_PARENT.to_owned()));
    }
    let page = insert(&mut transaction, id, signed.user_id, title, new.parent)
        .await
        .map_err(internal)?;
    transaction.commit().await.map_err(internal)?;
    tracing::info!(user = %signed.user_id, %page, "Wiki page created");
    tell(&state, id).await;
    let page = find(&state.database, id, page).await?;
    Ok((StatusCode::CREATED, Json(page)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/wiki-pages/{id}",
    tag = "wiki",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the page.")),
    request_body = WikiPageChange,
    responses(
        (status = 200, description = "The page with its new title or place. The pages below it go with it.", body = WikiPage),
        (status = 400, description = "The title is not valid, the page above does not exist, or it is below this page.", body = ApiError),
        (status = 404, description = "The page does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn change_wiki_page(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(change): Json<WikiPageChange>,
) -> Result<Json<WikiPage>, HttpError> {
    let place = place(&state.database, id, signed.user_id)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    place.permit(Action::WriteWiki)?;
    let organization = place.organization;
    let title = change.title.as_deref().map(parse_title).transpose()?;
    let mut transaction = state.database.begin().await.map_err(internal)?;
    if let Some(title) = title {
        sqlx::query("UPDATE wiki_pages SET title = $2 WHERE id = $1")
            .bind(id)
            .bind(title)
            .execute(&mut *transaction)
            .await
            .map_err(internal)?;
    }
    match change.parent {
        Patch::Keep => {}
        Patch::Clear => set_parent(&mut transaction, id, None)
            .await
            .map_err(internal)?,
        Patch::Set(parent) => put_below(&mut transaction, organization, id, parent).await?,
    }
    transaction.commit().await.map_err(internal)?;
    tell(&state, organization).await;
    Ok(Json(find(&state.database, organization, id).await?))
}

#[utoipa::path(
    put,
    path = "/api/v1/wiki-pages/{id}/state",
    tag = "wiki",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the page.")),
    request_body = ItemStateChange,
    responses(
        (status = 204, description = "The page is deleted, or it is in the tree again. The pages below a deleted page show below the next page above. The server keeps a deleted page for one year."),
        (status = 400, description = "A page has no archive.", body = ApiError),
        (status = 403, description = "Only an administrator, or the person who made the page, deletes and restores it.", body = ApiError),
        (status = 404, description = "The page does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn set_wiki_page_state(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(change): Json<ItemStateChange>,
) -> Result<StatusCode, HttpError> {
    let place = any_place(&state.database, id, signed.user_id)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    let own = place.created_by == Some(signed.user_id);
    place.permit(Action::DeleteWikiPage { own })?;
    let deletes = match change.state {
        ItemState::Active => false,
        ItemState::Deleted => true,
        ItemState::Archived => return Err(HttpError::Invalid(ONLY_DELETED.to_owned())),
    };
    if set_deleted(&state.database, id, deletes, signed.user_id)
        .await
        .map_err(internal)?
    {
        tracing::info!(user = %signed.user_id, page = %id, deletes, "Wiki page state changed");
        tell(&state, place.organization).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Only the persons who see the wiki get the message.
async fn tell(state: &AppState, organization: Uuid) {
    let message = ServerMessage::WikiChanged { organization };
    let readers = Some(Permission::SeeAllProjects);
    access::tell_organization(state, organization, readers, WIKI_PROTOCOL, &message).await;
}

fn parse_title(title: &str) -> Result<&str, HttpError> {
    let title = title.trim();
    let is_valid = (1..=MAX_PAGE_TITLE_CHARACTERS).contains(&title.chars().count())
        && !title.chars().any(char::is_control);
    if is_valid {
        Ok(title)
    } else {
        Err(HttpError::Invalid(format!(
            "A title needs 1 to {MAX_PAGE_TITLE_CHARACTERS} characters in one line."
        )))
    }
}

/// Where a page is, and what the person can do there.
pub(crate) struct Place {
    organization: Uuid,
    created_by: Option<Uuid>,
    is_deleted: bool,
    rights: Rights,
}

impl Place {
    pub(crate) fn allows(&self, action: Action) -> bool {
        allowed(&self.rights, action)
    }

    fn permit(&self, action: Action) -> Result<(), HttpError> {
        if self.allows(action) {
            Ok(())
        } else {
            Err(HttpError::Forbidden)
        }
    }
}

/// The place of a page that is in the tree. Nothing if the page does not exist, or if the person
/// does not see the wiki. The two cases have the same answer, so nobody learns of a page.
pub(crate) async fn place(
    pool: &PgPool,
    page: Uuid,
    user: Uuid,
) -> Result<Option<Place>, sqlx::Error> {
    let place = any_place(pool, page, user).await?;
    Ok(place.filter(|place| !place.is_deleted))
}

#[derive(sqlx::FromRow)]
struct PlaceRow {
    organization_id: Uuid,
    created_by: Option<Uuid>,
    is_deleted: bool,
    administrator: bool,
    permissions: Vec<String>,
}

async fn any_place(pool: &PgPool, page: Uuid, user: Uuid) -> Result<Option<Place>, sqlx::Error> {
    let row: Option<PlaceRow> = sqlx::query_as(
        "SELECT documents.organization_id, documents.created_by, \
         documents.deleted_at IS NOT NULL AS is_deleted, member_rights.administrator, member_rights.permissions \
         FROM wiki_pages JOIN documents ON documents.id = wiki_pages.id \
         JOIN member_rights ON member_rights.organization_id = documents.organization_id \
         WHERE wiki_pages.id = $1 AND member_rights.user_id = $2",
    )
    .bind(page)
    .bind(user)
    .fetch_optional(pool)
    .await?;
    let place = row.map(|row| Place {
        organization: row.organization_id,
        created_by: row.created_by,
        is_deleted: row.is_deleted,
        rights: access::rights_of((row.administrator, row.permissions)),
    });
    Ok(place.filter(|place| place.allows(Action::ReadWiki)))
}

#[derive(sqlx::FromRow)]
struct PageRow {
    id: Uuid,
    parent_id: Option<Uuid>,
    title: String,
    number: i64,
    is_deleted: bool,
    created_by: Option<Uuid>,
    changed_at: SqlTimestamp,
    changed_by_name: Option<String>,
}

async fn pages(pool: &PgPool, organization: Uuid) -> Result<Vec<WikiPage>, sqlx::Error> {
    let rows: Vec<PageRow> = sqlx::query_as(
        "SELECT wiki_pages.id, wiki_pages.parent_id, wiki_pages.title, wiki_pages.number, \
         documents.deleted_at IS NOT NULL AS is_deleted, documents.created_by, \
         COALESCE(latest.created_at, documents.created_at) AS changed_at, \
         users.name AS changed_by_name \
         FROM wiki_pages JOIN documents ON documents.id = wiki_pages.id \
         LEFT JOIN LATERAL (SELECT author_id, created_at FROM document_updates \
          WHERE document_id = documents.id ORDER BY sequence DESC LIMIT 1) latest ON true \
         LEFT JOIN users ON users.id = CASE WHEN latest.created_at IS NULL \
          THEN documents.created_by ELSE latest.author_id END \
         WHERE documents.organization_id = $1 ORDER BY lower(wiki_pages.title), wiki_pages.id",
    )
    .bind(organization)
    .fetch_all(pool)
    .await?;
    let places: HashMap<Uuid, (Option<Uuid>, bool)> = rows
        .iter()
        .map(|row| (row.id, (row.parent_id, row.is_deleted)))
        .collect();
    Ok(rows
        .into_iter()
        .filter(|row| !row.is_deleted)
        .map(|row| WikiPage {
            id: row.id,
            parent: shown_parent(row.parent_id, &places),
            title: row.title,
            number: row.number,
            created_by: row.created_by,
            changed_at: row.changed_at.to_jiff(),
            changed_by_name: row.changed_by_name,
        })
        .collect())
}

/// The next page above that is not deleted. The map has the page above each page, and if the
/// page is deleted.
fn shown_parent(
    mut parent: Option<Uuid>,
    places: &HashMap<Uuid, (Option<Uuid>, bool)>,
) -> Option<Uuid> {
    while let Some(&(above, true)) = parent.and_then(|id| places.get(&id)) {
        parent = above;
    }
    parent
}

async fn find(pool: &PgPool, organization: Uuid, page: Uuid) -> Result<WikiPage, HttpError> {
    let pages = pages(pool, organization).await.map_err(internal)?;
    let page = pages.into_iter().find(|found| found.id == page);
    page.ok_or(HttpError::NotFound)
}

/// The page with this number and its title. The caller checks that the person reads the wiki.
pub(crate) async fn page_by_number(
    pool: &PgPool,
    organization: Uuid,
    number: i64,
) -> Result<Option<(Uuid, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT wiki_pages.id, wiki_pages.title FROM wiki_pages \
         JOIN documents ON documents.id = wiki_pages.id \
         WHERE documents.organization_id = $1 AND wiki_pages.number = $2 \
         AND documents.deleted_at IS NULL",
    )
    .bind(organization)
    .bind(number)
    .fetch_optional(pool)
    .await
}

async fn insert(
    connection: &mut PgConnection,
    organization: Uuid,
    user: Uuid,
    title: &str,
    parent: Option<Uuid>,
) -> Result<Uuid, sqlx::Error> {
    let page = Uuid::now_v7();
    sqlx::query("INSERT INTO documents (id, organization_id, created_by) VALUES ($1, $2, $3)")
        .bind(page)
        .bind(organization)
        .bind(user)
        .execute(&mut *connection)
        .await?;
    let number = references::allocate(&mut *connection, organization).await?;
    sqlx::query("INSERT INTO wiki_pages (id, parent_id, title, number) VALUES ($1, $2, $3, $4)")
        .bind(page)
        .bind(parent)
        .bind(title)
        .bind(number)
        .execute(connection)
        .await?;
    Ok(page)
}

/// If the page is in the tree of this organization.
async fn is_page_of(
    connection: &mut PgConnection,
    organization: Uuid,
    page: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM wiki_pages JOIN documents ON documents.id = wiki_pages.id \
         WHERE wiki_pages.id = $1 AND documents.organization_id = $2 \
         AND documents.deleted_at IS NULL)",
    )
    .bind(page)
    .bind(organization)
    .fetch_one(connection)
    .await
}

async fn put_below(
    connection: &mut PgConnection,
    organization: Uuid,
    page: Uuid,
    parent: Uuid,
) -> Result<(), HttpError> {
    // Two moves at the same time could make a loop.
    sqlx::query("SELECT FROM organizations WHERE id = $1 FOR NO KEY UPDATE")
        .bind(organization)
        .execute(&mut *connection)
        .await
        .map_err(internal)?;
    if !is_page_of(connection, organization, parent)
        .await
        .map_err(internal)?
    {
        return Err(HttpError::Invalid(NO_PARENT.to_owned()));
    }
    let is_loop: bool = sqlx::query_scalar(
        "WITH RECURSIVE above AS (SELECT id, parent_id FROM wiki_pages WHERE id = $1 \
         UNION SELECT wiki_pages.id, wiki_pages.parent_id FROM wiki_pages \
         JOIN above ON wiki_pages.id = above.parent_id) \
         SELECT EXISTS (SELECT FROM above WHERE id = $2)",
    )
    .bind(parent)
    .bind(page)
    .fetch_one(&mut *connection)
    .await
    .map_err(internal)?;
    if is_loop {
        return Err(HttpError::Invalid(LOOP.to_owned()));
    }
    set_parent(connection, page, Some(parent))
        .await
        .map_err(internal)
}

async fn set_parent(
    connection: &mut PgConnection,
    page: Uuid,
    parent: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE wiki_pages SET parent_id = $2 WHERE id = $1")
        .bind(page)
        .bind(parent)
        .execute(connection)
        .await?;
    Ok(())
}

/// Gives `false` if the page had this state before.
async fn set_deleted(
    pool: &PgPool,
    page: Uuid,
    deletes: bool,
    user: Uuid,
) -> Result<bool, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let organization: Option<Uuid> = sqlx::query_scalar(
        "UPDATE documents SET deleted_at = CASE WHEN $2 THEN now() END \
         WHERE id = $1 AND (deleted_at IS NULL) = $2 RETURNING organization_id",
    )
    .bind(page)
    .bind(deletes)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(organization) = organization else {
        return Ok(false);
    };
    let title: String = sqlx::query_scalar(
        "UPDATE wiki_pages SET deleted_by = CASE WHEN $2 THEN $3 END WHERE id = $1 \
         RETURNING title",
    )
    .bind(page)
    .bind(deletes)
    .bind(user)
    .fetch_one(&mut *transaction)
    .await?;
    let action = if deletes {
        AuditAction::WikiPageDeleted
    } else {
        AuditAction::WikiPageRestored
    };
    audit::record(
        &mut *transaction,
        organization,
        Some(user),
        action,
        &title,
        "",
    )
    .await?;
    transaction.commit().await?;
    Ok(true)
}

#[derive(sqlx::FromRow)]
struct RemovedRow {
    id: Uuid,
    title: String,
    created_by: Option<Uuid>,
    deleted_at: SqlTimestamp,
    by_name: Option<String>,
    until: SqlTimestamp,
}

/// The deleted pages that the person can restore. The last one comes first.
pub(crate) async fn removed(
    pool: &PgPool,
    organization: Uuid,
    user: Uuid,
    rights: &Rights,
) -> Result<Vec<RemovedWikiPage>, sqlx::Error> {
    let rows: Vec<RemovedRow> = sqlx::query_as(
        "SELECT wiki_pages.id, wiki_pages.title, documents.created_by, documents.deleted_at, \
         users.name AS by_name, documents.deleted_at + interval '1 year' AS until \
         FROM wiki_pages JOIN documents ON documents.id = wiki_pages.id \
         LEFT JOIN users ON users.id = wiki_pages.deleted_by \
         WHERE documents.organization_id = $1 AND documents.deleted_at IS NOT NULL \
         ORDER BY documents.deleted_at DESC, wiki_pages.title, wiki_pages.id",
    )
    .bind(organization)
    .fetch_all(pool)
    .await?;
    let can_restore = |row: &RemovedRow| {
        let own = row.created_by == Some(user);
        allowed(rights, Action::DeleteWikiPage { own })
    };
    Ok(rows
        .into_iter()
        .filter(can_restore)
        .map(|row| RemovedWikiPage {
            id: row.id,
            title: row.title,
            removal: Removal {
                state: ItemState::Deleted,
                at: row.deleted_at.to_jiff(),
                by_name: row.by_name,
                until: Some(row.until.to_jiff()),
            },
        })
        .collect())
}

/// Removes the pages for good that were deleted one year before `now`. Gives their number. The
/// pages below one of them go to the page above it.
pub(crate) async fn purge(pool: &PgPool, now: Timestamp) -> Result<usize, sqlx::Error> {
    let old: Vec<Uuid> = sqlx::query_scalar(
        "SELECT wiki_pages.id FROM wiki_pages JOIN documents ON documents.id = wiki_pages.id \
         WHERE documents.deleted_at <= $1 - interval '1 year'",
    )
    .bind(SqlTimestamp::from(now))
    .fetch_all(pool)
    .await?;
    for page in &old {
        let mut transaction = pool.begin().await?;
        sqlx::query(
            "UPDATE wiki_pages SET parent_id = gone.parent_id FROM wiki_pages gone \
             WHERE gone.id = $1 AND wiki_pages.parent_id = $1",
        )
        .bind(page)
        .execute(&mut *transaction)
        .await?;
        sqlx::query("DELETE FROM documents WHERE id = $1 AND deleted_at IS NOT NULL")
            .bind(page)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
    }
    Ok(old.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_one_line_with_1_to_200_characters() {
        assert_eq!(parse_title(" House style ").unwrap(), "House style");
        for title in ["", "  ", "Two\nlines", &"x".repeat(201)] {
            assert!(parse_title(title).is_err(), "{title:?}");
        }
    }

    #[test]
    fn a_page_shows_below_the_next_page_above_that_is_not_deleted() {
        let [press, covers, colors, lost] = [1, 2, 3, 4].map(Uuid::from_u128);
        let places = HashMap::from([
            (press, (None, false)),
            (covers, (Some(press), true)),
            (colors, (Some(covers), true)),
            (lost, (None, true)),
        ]);

        assert_eq!(shown_parent(Some(colors), &places), Some(press));
        assert_eq!(shown_parent(Some(press), &places), Some(press));
        assert_eq!(shown_parent(Some(lost), &places), None);
        assert_eq!(shown_parent(None, &places), None);
    }
}
