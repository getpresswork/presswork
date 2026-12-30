use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::live::{ANNOTATION_PROTOCOL, ServerMessage};
use presswork_api::{
    Annotation, AnnotationChange, AnnotationReply, ApiError, NewAnnotation, NewComment, PageArea,
};
use presswork_domain::Action;
use sqlx::PgPool;
use uuid::Uuid;

use crate::http::{Caller, HttpError};
use crate::routes::{AppState, authorize};
use crate::{library, notifications, tickets, work};

const MAX_AREAS: usize = 500;
const MAX_QUOTE: usize = 10_000;
const MAX_NOTE: usize = 4_000;
const SELECT: &str = "SELECT annotations.id, annotations.edition_id, annotations.page, \
                      annotations.areas, annotations.quote, annotations.note, \
                      annotations.shared, annotations.author_id, COALESCE(users.name, ''), \
                      annotations.created_at FROM annotations \
                      LEFT JOIN users ON users.id = annotations.author_id";

type Row = (
    Uuid,
    Uuid,
    i32,
    Vec<f32>,
    String,
    String,
    bool,
    Option<Uuid>,
    String,
    SqlTimestamp,
);
type ReplyRow = (Uuid, Uuid, Option<Uuid>, String, String, SqlTimestamp);

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/editions/{id}/annotations",
            get(list_annotations).post(add_annotation),
        )
        .route(
            "/api/v1/annotations/{id}",
            patch(change_annotation).delete(delete_annotation),
        )
        .route("/api/v1/annotations/{id}/replies", post(add_reply))
        .route(
            "/api/v1/annotations/{id}/replies/{reply}",
            delete(delete_reply),
        )
}

#[utoipa::path(
    get,
    path = "/api/v1/editions/{id}/annotations",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the edition.")),
    responses(
        (status = 200, description = "The shared annotations of the edition and the private annotations of the user, in the sequence of the pages.", body = [Annotation]),
        (status = 404, description = "The edition does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn list_annotations(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Annotation>>, HttpError> {
    may_read(&state, id, signed.user_id).await?;
    let found = list(&state.database, id, signed.user_id)
        .await
        .map_err(internal)?;
    Ok(Json(found))
}

#[utoipa::path(
    post,
    path = "/api/v1/editions/{id}/annotations",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the edition.")),
    request_body = NewAnnotation,
    responses(
        (status = 201, description = "The new annotation. The areas are in points, from the top left corner of the page.", body = Annotation),
        (status = 400, description = "A value is not valid.", body = ApiError),
        (status = 404, description = "The edition does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn add_annotation(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(new): Json<NewAnnotation>,
) -> Result<(StatusCode, Json<Annotation>), HttpError> {
    let organization = may_read(&state, id, signed.user_id).await?;
    check(&new).map_err(|problem| HttpError::Invalid(problem.to_owned()))?;
    let added = add(&state.database, id, signed.user_id, &new)
        .await
        .map_err(internal)?;
    if added.shared {
        tell(&state, organization, id).await;
    }
    Ok((StatusCode::CREATED, Json(added)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/annotations/{id}",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the annotation.")),
    request_body = AnnotationChange,
    responses(
        (status = 200, description = "The changed annotation.", body = Annotation),
        (status = 400, description = "The note is too long.", body = ApiError),
        (status = 404, description = "The user has no annotation with this ID.", body = ApiError)
    )
)]
pub(crate) async fn change_annotation(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(change): Json<AnnotationChange>,
) -> Result<Json<Annotation>, HttpError> {
    if change
        .note
        .as_ref()
        .is_some_and(|note| note.chars().count() > MAX_NOTE)
    {
        return Err(HttpError::Invalid(NOTE_TOO_LONG.to_owned()));
    }
    let organization = may_change(&state, id, signed.user_id).await?;
    let changed = change_own(&state.database, id, signed.user_id, &change)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    if changed.shared || change.shared.is_some() {
        tell(&state, organization, changed.edition_id).await;
    }
    Ok(Json(changed))
}

#[utoipa::path(
    delete,
    path = "/api/v1/annotations/{id}",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the annotation.")),
    responses(
        (status = 204, description = "The annotation is deleted."),
        (status = 404, description = "The user has no annotation with this ID.", body = ApiError)
    )
)]
pub(crate) async fn delete_annotation(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    let organization = may_change(&state, id, signed.user_id).await?;
    let (edition, shared) = delete_own(&state.database, id, signed.user_id)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    if shared {
        tell(&state, organization, edition).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/annotations/{id}/replies",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the annotation.")),
    request_body = NewComment,
    responses(
        (status = 201, description = "The annotation with the new reply.", body = Annotation),
        (status = 400, description = "The reply is empty or too long.", body = ApiError),
        (status = 404, description = "The annotation does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn add_reply(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(new): Json<NewComment>,
) -> Result<(StatusCode, Json<Annotation>), HttpError> {
    let user = signed.user_id;
    let (organization, before) = may_see(&state, id, user).await?;
    let text = storable(&new.text);
    if text.is_empty() || text.chars().count() > MAX_NOTE {
        return Err(HttpError::Invalid(REPLY_LENGTH.to_owned()));
    }
    let reply = insert_reply(&state.database, id, user, &text)
        .await
        .map_err(internal)?;
    let after = find(&state.database, id, user).await.map_err(internal)?;
    if before.shared {
        tell(&state, organization, before.edition_id).await;
        tell_readers(&state, organization, id, reply, user, &text).await?;
    }
    Ok((StatusCode::CREATED, Json(after)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/annotations/{id}/replies/{reply}",
    tag = "library",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the annotation."),
        ("reply" = Uuid, Path, description = "The ID of the reply.")
    ),
    responses(
        (status = 200, description = "The annotation without the reply.", body = Annotation),
        (status = 404, description = "The user has no reply with this ID.", body = ApiError)
    )
)]
pub(crate) async fn delete_reply(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, reply)): Path<(Uuid, Uuid)>,
) -> Result<Json<Annotation>, HttpError> {
    let user = signed.user_id;
    let (organization, before) = may_see(&state, id, user).await?;
    let deleted = sqlx::query(
        "DELETE FROM annotation_replies WHERE id = $1 AND annotation_id = $2 AND author_id = $3",
    )
    .bind(reply)
    .bind(id)
    .bind(user)
    .execute(&state.database)
    .await
    .map_err(internal)?;
    if deleted.rows_affected() == 0 {
        return Err(HttpError::NotFound);
    }
    if before.shared {
        tell(&state, organization, before.edition_id).await;
    }
    let after = find(&state.database, id, user).await.map_err(internal)?;
    Ok(Json(after))
}

/// Reports the members that the shared annotations of an edition changed.
async fn tell(state: &AppState, organization: Uuid, edition: Uuid) {
    let message = ServerMessage::AnnotationsChanged { edition };
    state
        .hub
        .tell_since(organization, ANNOTATION_PROTOCOL, &message)
        .await;
}

/// Puts the reply into the inboxes of the author, the persons who replied, and the persons
/// whom the reply mentions.
async fn tell_readers(
    state: &AppState,
    organization: Uuid,
    annotation: Uuid,
    reply: Uuid,
    actor: Uuid,
    text: &str,
) -> Result<(), HttpError> {
    let members = work::members(&state.database, organization).await?;
    let mentioned = tickets::mentioned(text, &members);
    let participants = participants(&state.database, annotation)
        .await
        .map_err(internal)?;
    let recipients = notifications::recipients(participants, actor, &mentioned);
    let notices = notifications::notify_annotation(&state.database, reply, actor, &recipients)
        .await
        .map_err(internal)?;
    for (user, notification) in notices {
        let message = ServerMessage::Notified {
            notification: Box::new(notification),
        };
        state
            .hub
            .tell_user_since(user, ANNOTATION_PROTOCOL, &message)
            .await;
    }
    Ok(())
}

const NOTE_TOO_LONG: &str = "A note can have 4000 characters or fewer.";
const REPLY_LENGTH: &str = "A reply needs 1 to 4000 characters.";

fn check(new: &NewAnnotation) -> Result<(), &'static str> {
    if new.page == 0 || i32::try_from(new.page).is_err() {
        return Err("The page number is not valid.");
    }
    if new.areas.is_empty() || new.areas.len() > MAX_AREAS {
        return Err("An annotation needs 1 to 500 areas.");
    }
    let is_valid = |area: &PageArea| {
        [area.x, area.y, area.width, area.height]
            .iter()
            .all(|number| number.is_finite())
            && area.width > 0.0
            && area.height > 0.0
    };
    if !new.areas.iter().all(is_valid) {
        return Err("An area of the annotation is not valid.");
    }
    if new.quote.chars().count() > MAX_QUOTE {
        return Err("The marked text can have 10,000 characters or fewer.");
    }
    if new.note.chars().count() > MAX_NOTE {
        return Err(NOTE_TOO_LONG);
    }
    Ok(())
}

async fn may_read(state: &AppState, edition: Uuid, user: Uuid) -> Result<Uuid, HttpError> {
    let (organization, _) = library::edition_owner(&state.database, edition)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(state, organization, user, Action::ReadLibrary).await?;
    Ok(organization)
}

async fn may_see(
    state: &AppState,
    annotation: Uuid,
    user: Uuid,
) -> Result<(Uuid, Annotation), HttpError> {
    let found = visible(&state.database, annotation, user)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    let organization = may_read(state, found.edition_id, user).await?;
    Ok((organization, found))
}

async fn may_change(state: &AppState, annotation: Uuid, user: Uuid) -> Result<Uuid, HttpError> {
    let edition: Option<Uuid> =
        sqlx::query_scalar("SELECT edition_id FROM annotations WHERE id = $1 AND author_id = $2")
            .bind(annotation)
            .bind(user)
            .fetch_optional(&state.database)
            .await
            .map_err(internal)?;
    may_read(state, edition.ok_or(HttpError::NotFound)?, user).await
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the function goes to map_err, which gives the value"
)]
fn internal(error: sqlx::Error) -> HttpError {
    HttpError::Internal(error.to_string())
}

fn annotation(row: Row, user: Uuid) -> Annotation {
    let (id, edition_id, page, areas, quote, note, shared, author_id, author_name, created) = row;
    Annotation {
        id,
        edition_id,
        page: u32::try_from(page).unwrap_or(1),
        areas: areas
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[x, y, width, height]| PageArea {
                x,
                y,
                width,
                height,
            })
            .collect(),
        quote,
        note,
        shared,
        own: author_id == Some(user),
        author_id,
        author_name,
        created_at: created.to_jiff(),
        replies: Vec::new(),
    }
}

/// Adds its replies to each annotation, the oldest reply first.
async fn with_replies(
    pool: &PgPool,
    mut annotations: Vec<Annotation>,
    user: Uuid,
) -> Result<Vec<Annotation>, sqlx::Error> {
    let ids: Vec<Uuid> = annotations.iter().map(|annotation| annotation.id).collect();
    let rows: Vec<ReplyRow> = sqlx::query_as(
        "SELECT annotation_replies.annotation_id, annotation_replies.id, \
         annotation_replies.author_id, COALESCE(users.name, ''), annotation_replies.text, \
         annotation_replies.created_at FROM annotation_replies \
         LEFT JOIN users ON users.id = annotation_replies.author_id \
         WHERE annotation_replies.annotation_id = ANY($1) \
         ORDER BY annotation_replies.created_at, annotation_replies.id",
    )
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    let mut replies: HashMap<Uuid, Vec<AnnotationReply>> = HashMap::new();
    for (annotation, id, author, author_name, text, created) in rows {
        replies
            .entry(annotation)
            .or_default()
            .push(AnnotationReply {
                id,
                author_name,
                text,
                own: author == Some(user),
                created_at: created.to_jiff(),
            });
    }
    for annotation in &mut annotations {
        annotation.replies = replies.remove(&annotation.id).unwrap_or_default();
    }
    Ok(annotations)
}

async fn list(pool: &PgPool, edition: Uuid, user: Uuid) -> Result<Vec<Annotation>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} WHERE annotations.edition_id = $1 \
         AND (annotations.shared OR annotations.author_id = $2) \
         ORDER BY annotations.page, annotations.areas[2], annotations.id"
    )))
    .bind(edition)
    .bind(user)
    .fetch_all(pool)
    .await?;
    let found = rows.into_iter().map(|row| annotation(row, user)).collect();
    with_replies(pool, found, user).await
}

async fn visible(pool: &PgPool, id: Uuid, user: Uuid) -> Result<Option<Annotation>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} WHERE annotations.id = $1 \
         AND (annotations.shared OR annotations.author_id = $2)"
    )))
    .bind(id)
    .bind(user)
    .fetch_optional(pool)
    .await?;
    let found = row.map(|row| annotation(row, user)).into_iter().collect();
    Ok(with_replies(pool, found, user).await?.pop())
}

async fn find(pool: &PgPool, id: Uuid, user: Uuid) -> Result<Annotation, sqlx::Error> {
    visible(pool, id, user)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

async fn insert_reply(
    pool: &PgPool,
    annotation: Uuid,
    user: Uuid,
    text: &str,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO annotation_replies (id, annotation_id, author_id, text) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(annotation)
    .bind(user)
    .bind(text)
    .execute(pool)
    .await?;
    Ok(id)
}

async fn participants(pool: &PgPool, annotation: Uuid) -> Result<Vec<Uuid>, sqlx::Error> {
    let persons: Vec<Option<Uuid>> = sqlx::query_scalar(
        "SELECT author_id FROM annotations WHERE id = $1 \
         UNION SELECT author_id FROM annotation_replies WHERE annotation_id = $1",
    )
    .bind(annotation)
    .fetch_all(pool)
    .await?;
    Ok(persons.into_iter().flatten().collect())
}

fn storable(text: &str) -> String {
    text.replace('\0', "").trim().to_owned()
}

async fn add(
    pool: &PgPool,
    edition: Uuid,
    user: Uuid,
    new: &NewAnnotation,
) -> Result<Annotation, sqlx::Error> {
    let id = Uuid::now_v7();
    let areas: Vec<f32> = new
        .areas
        .iter()
        .flat_map(|area| [area.x, area.y, area.width, area.height])
        .collect();
    sqlx::query(
        "INSERT INTO annotations (id, edition_id, page, areas, quote, note, shared, author_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(edition)
    .bind(i32::try_from(new.page).unwrap_or(i32::MAX))
    .bind(&areas)
    .bind(storable(&new.quote))
    .bind(storable(&new.note))
    .bind(new.shared)
    .bind(user)
    .execute(pool)
    .await?;
    find(pool, id, user).await
}

async fn change_own(
    pool: &PgPool,
    id: Uuid,
    user: Uuid,
    change: &AnnotationChange,
) -> Result<Option<Annotation>, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE annotations SET note = COALESCE($3, note), shared = COALESCE($4, shared) \
         WHERE id = $1 AND author_id = $2",
    )
    .bind(id)
    .bind(user)
    .bind(change.note.as_deref().map(storable))
    .bind(change.shared)
    .execute(pool)
    .await?;
    if changed.rows_affected() == 0 {
        return Ok(None);
    }
    find(pool, id, user).await.map(Some)
}

/// Gives the edition of the deleted annotation, and whether the annotation was shared.
async fn delete_own(
    pool: &PgPool,
    id: Uuid,
    user: Uuid,
) -> Result<Option<(Uuid, bool)>, sqlx::Error> {
    sqlx::query_as(
        "DELETE FROM annotations WHERE id = $1 AND author_id = $2 RETURNING edition_id, shared",
    )
    .bind(id)
    .bind(user)
    .fetch_optional(pool)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::create_user;
    use crate::links::create_organization;
    use crate::testing::test_database;

    fn new(page: u32, note: &str, shared: bool) -> NewAnnotation {
        NewAnnotation {
            page,
            areas: vec![PageArea {
                x: 10.0,
                y: 20.0,
                width: 80.0,
                height: 12.0,
            }],
            quote: "Good paper".to_owned(),
            note: note.to_owned(),
            shared,
        }
    }

    #[test]
    fn only_a_complete_annotation_passes_the_check() {
        assert_eq!(check(&new(1, "", false)), Ok(()));
        assert!(check(&new(0, "", false)).is_err());
        assert!(check(&new(1, &"a".repeat(MAX_NOTE + 1), false)).is_err());
        let mut none = new(1, "", false);
        none.areas.clear();
        assert!(check(&none).is_err());
        let mut flat = new(1, "", false);
        flat.areas[0].height = 0.0;
        assert!(check(&flat).is_err());
        let mut endless = new(1, "", false);
        endless.areas[0].x = f32::NAN;
        assert!(check(&endless).is_err());
        let mut long = new(1, "", false);
        long.quote = "a".repeat(MAX_QUOTE + 1);
        assert!(check(&long).is_err());
    }

    #[test]
    fn the_database_can_keep_each_text_of_a_page() {
        assert_eq!(storable(" Good\0 paper\n"), "Good paper");
    }

    #[tokio::test]
    async fn a_private_annotation_shows_only_to_its_author() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let password = "correct horse battery";
        let ann = create_user(pool, "ann@example.com", "Ann", password)
            .await
            .unwrap();
        let bob = create_user(pool, "bob@example.com", "Bob", password)
            .await
            .unwrap();
        let (work, edition) = (Uuid::now_v7(), Uuid::now_v7());
        sqlx::query(
            "INSERT INTO works (id, organization_id, key, title) VALUES ($1, $2, 'notes', 'Notes')",
        )
        .bind(work)
        .bind(press.id)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO editions (id, work_id) VALUES ($1, $2)")
            .bind(edition)
            .bind(work)
            .execute(pool)
            .await
            .unwrap();

        let private = add(pool, edition, ann.id, &new(2, " Check this. ", false))
            .await
            .unwrap();
        let shared = add(pool, edition, bob.id, &new(1, "", true)).await.unwrap();

        assert_eq!(private.note, "Check this.");
        assert_eq!(private.author_name, "Ann");
        assert_eq!(private.areas, new(2, "", false).areas);
        assert_eq!(
            list(pool, edition, ann.id).await.unwrap(),
            [
                Annotation {
                    own: false,
                    ..shared.clone()
                },
                private.clone()
            ]
        );
        assert_eq!(
            list(pool, edition, bob.id).await.unwrap(),
            std::slice::from_ref(&shared)
        );

        let change = AnnotationChange {
            note: None,
            shared: Some(true),
        };
        assert_eq!(
            change_own(pool, private.id, bob.id, &change).await.unwrap(),
            None
        );
        let changed = change_own(pool, private.id, ann.id, &change)
            .await
            .unwrap()
            .unwrap();
        assert!(changed.shared);
        assert_eq!(changed.note, "Check this.");
        assert_eq!(list(pool, edition, bob.id).await.unwrap().len(), 2);

        assert_eq!(delete_own(pool, shared.id, ann.id).await.unwrap(), None);
        assert_eq!(
            delete_own(pool, shared.id, bob.id).await.unwrap(),
            Some((edition, true))
        );
        assert_eq!(list(pool, edition, ann.id).await.unwrap(), [changed]);
    }
}
