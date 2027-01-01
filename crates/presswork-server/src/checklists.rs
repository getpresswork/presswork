//! The checklist of a task: its items, and who completed each one.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{patch, post};
use axum::{Json, Router};
use presswork_api::{ApiError, ChecklistItemChange, NewChecklistItem, Task};
use presswork_domain::Action;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::access::authorize_project;
use crate::http::{Caller, HttpError};
use crate::routes::AppState;
use crate::work::{self, WorkError, parse_title};

pub(crate) const MAX_ITEMS: usize = 100;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/tasks/{id}/checklist", post(add_checklist_item))
        .route(
            "/api/v1/tasks/{id}/checklist/{item}",
            patch(change_checklist_item).delete(delete_checklist_item),
        )
}

async fn may_write(state: &AppState, task: Uuid, user: Uuid) -> Result<(), HttpError> {
    let (project, _) = work::task_owner(&state.database, task)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize_project(state, project, user, Action::WriteTasks).await?;
    Ok(())
}

#[utoipa::path(
    post,
    path = "/api/v1/tasks/{id}/checklist",
    tag = "tasks",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the task."),
        ("Idempotency-Key" = Option<Uuid>, Header, description = "A UUID of your own. If you send the same request again with this key, the server makes no second item, and gives the first answer. The server keeps a key for 30 days.")
    ),
    request_body = NewChecklistItem,
    responses(
        (status = 201, description = "The task with the new item at the end of its checklist.", body = Task),
        (status = 400, description = "The text is not valid, or the checklist has 100 items.", body = ApiError),
        (status = 404, description = "The task does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn add_checklist_item(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewChecklistItem>,
) -> Result<(StatusCode, Json<Task>), HttpError> {
    may_write(&state, id, signed.user_id).await?;
    let task = add(&state.database, id, &request.text).await?;
    Ok((StatusCode::CREATED, Json(task)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/tasks/{id}/checklist/{item}",
    tag = "tasks",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the task."),
        ("item" = Uuid, Path, description = "The ID of the item.")
    ),
    request_body = ChecklistItemChange,
    responses(
        (status = 200, description = "The task with the changed item. A completed item has the person and the time.", body = Task),
        (status = 400, description = "The text is not valid.", body = ApiError),
        (status = 404, description = "The task or the item does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn change_checklist_item(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, item)): Path<(Uuid, Uuid)>,
    Json(request): Json<ChecklistItemChange>,
) -> Result<Json<Task>, HttpError> {
    may_write(&state, id, signed.user_id).await?;
    Ok(Json(
        change(&state.database, id, item, signed.user_id, &request).await?,
    ))
}

#[utoipa::path(
    delete,
    path = "/api/v1/tasks/{id}/checklist/{item}",
    tag = "tasks",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the task."),
        ("item" = Uuid, Path, description = "The ID of the item.")
    ),
    responses(
        (status = 200, description = "The task without the item, also if the item was deleted before.", body = Task),
        (status = 404, description = "The task does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn delete_checklist_item(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, item)): Path<(Uuid, Uuid)>,
) -> Result<Json<Task>, HttpError> {
    may_write(&state, id, signed.user_id).await?;
    Ok(Json(delete(&state.database, id, item).await?))
}

/// The texts of a new checklist without the space around them.
pub(crate) fn parse_items(items: &[String]) -> Result<Vec<&str>, WorkError> {
    if items.len() > MAX_ITEMS {
        return Err(WorkError::LongChecklist);
    }
    items.iter().map(|item| parse_item(item)).collect()
}

fn parse_item(text: &str) -> Result<&str, WorkError> {
    parse_title(text).map_err(|_| WorkError::InvalidItem)
}

pub(crate) async fn insert(
    connection: &mut PgConnection,
    task: Uuid,
    items: &[&str],
) -> Result<(), sqlx::Error> {
    if items.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = items.iter().map(|_| Uuid::now_v7()).collect();
    sqlx::query(
        "INSERT INTO checklist_items (id, task_id, text) \
         SELECT item.id, $2, item.text FROM unnest($1::uuid[], $3::text[]) AS item (id, text)",
    )
    .bind(ids)
    .bind(task)
    .bind(items)
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn add(pool: &PgPool, task: Uuid, text: &str) -> Result<Task, WorkError> {
    let text = parse_item(text)?;
    let mut transaction = pool.begin().await?;
    // The lock keeps two persons from a checklist with more than the permitted items.
    sqlx::query("SELECT id FROM tasks WHERE id = $1 FOR UPDATE")
        .bind(task)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or(WorkError::NotFound)?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM checklist_items WHERE task_id = $1")
        .bind(task)
        .fetch_one(&mut *transaction)
        .await?;
    if usize::try_from(count).is_ok_and(|count| count >= MAX_ITEMS) {
        return Err(WorkError::LongChecklist);
    }
    insert(&mut transaction, task, &[text]).await?;
    let task = work::touched_task(&mut transaction, task).await?;
    transaction.commit().await?;
    Ok(task)
}

pub(crate) async fn change(
    pool: &PgPool,
    task: Uuid,
    item: Uuid,
    user: Uuid,
    change: &ChecklistItemChange,
) -> Result<Task, WorkError> {
    let text = change.text.as_deref().map(parse_item).transpose()?;
    let mut transaction = pool.begin().await?;
    // A second person who completes the item does not take the place of the first one.
    let changed = sqlx::query(
        "UPDATE checklist_items SET text = COALESCE($3, text), \
         done_by = CASE WHEN $4 IS NULL OR ($4 AND done_at IS NOT NULL) THEN done_by \
                        WHEN $4 THEN $5 END, \
         done_at = CASE WHEN $4 IS NULL OR ($4 AND done_at IS NOT NULL) THEN done_at \
                        WHEN $4 THEN now() END \
         WHERE task_id = $1 AND id = $2",
    )
    .bind(task)
    .bind(item)
    .bind(text)
    .bind(change.done)
    .bind(user)
    .execute(&mut *transaction)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(WorkError::NotFound);
    }
    let task = work::touched_task(&mut transaction, task).await?;
    transaction.commit().await?;
    Ok(task)
}

pub(crate) async fn delete(pool: &PgPool, task: Uuid, item: Uuid) -> Result<Task, WorkError> {
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM checklist_items WHERE task_id = $1 AND id = $2")
        .bind(task)
        .bind(item)
        .execute(&mut *transaction)
        .await?;
    let task = work::touched_task(&mut transaction, task).await?;
    transaction.commit().await?;
    Ok(task)
}

#[cfg(test)]
mod tests {
    use presswork_api::NewTask;

    use super::*;
    use crate::accounts::create_user;
    use crate::links::create_organization;
    use crate::testing::{TestDatabase, test_database};
    use crate::work::{create_project, create_task, tasks};

    struct Press {
        project: Uuid,
        ann: Uuid,
        bob: Uuid,
        task: Task,
    }

    async fn press(database: &TestDatabase, items: &[&str]) -> Press {
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let project = create_project(pool, press.id, "Notes").await.unwrap().id;
        let [ann, bob] = ["ann@example.org", "bob@example.org"]
            .map(|email| create_user(pool, email, "Someone", "correct horse battery"));
        let (ann, bob) = (ann.await.unwrap().id, bob.await.unwrap().id);
        let new = NewTask {
            title: "Proof the cover".to_owned(),
            checklist: items.iter().map(|item| (*item).to_owned()).collect(),
            ..NewTask::default()
        };
        let task = create_task(pool, project, ann, &new).await.unwrap();
        Press {
            project,
            ann,
            bob,
            task,
        }
    }

    fn texts(task: &Task) -> Vec<&str> {
        let items = task.checklist.as_deref().unwrap();
        items.iter().map(|item| item.text.as_str()).collect()
    }

    fn done(done: bool) -> ChecklistItemChange {
        ChecklistItemChange {
            done: Some(done),
            ..ChecklistItemChange::default()
        }
    }

    #[tokio::test]
    async fn a_new_item_goes_to_the_end_of_the_checklist() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database, &["Spine", " Barcode "]).await;

        let changed = add(&database.pool, press.task.id, " Colors ")
            .await
            .unwrap();

        assert_eq!(texts(&press.task), ["Spine", "Barcode"]);
        assert_eq!(texts(&changed), ["Spine", "Barcode", "Colors"]);
        assert_eq!(
            tasks(&database.pool, press.project).await.unwrap(),
            [changed]
        );
    }

    #[tokio::test]
    async fn the_first_person_who_completes_an_item_stays_with_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database, &["Spine"]).await;
        let (pool, task) = (&database.pool, press.task.id);
        let item = press.task.checklist.as_ref().unwrap()[0].id;

        let first = change(pool, task, item, press.ann, &done(true))
            .await
            .unwrap();
        let second = change(pool, task, item, press.bob, &done(true))
            .await
            .unwrap();

        let completed = &first.checklist.as_ref().unwrap()[0];
        assert_eq!(completed.done_by, Some(press.ann));
        assert!(completed.done_at.is_some());
        assert_eq!(second.checklist, first.checklist);
        let open = change(pool, task, item, press.bob, &done(false))
            .await
            .unwrap();
        assert_eq!(open.checklist, press.task.checklist);
    }

    #[tokio::test]
    async fn a_new_text_does_not_open_a_completed_item() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database, &["Spine"]).await;
        let (pool, task) = (&database.pool, press.task.id);
        let item = press.task.checklist.as_ref().unwrap()[0].id;
        change(pool, task, item, press.ann, &done(true))
            .await
            .unwrap();
        let text = ChecklistItemChange {
            text: Some(" Width of the spine ".to_owned()),
            ..ChecklistItemChange::default()
        };

        let changed = change(pool, task, item, press.bob, &text).await.unwrap();

        assert_eq!(texts(&changed), ["Width of the spine"]);
        assert_eq!(changed.checklist.unwrap()[0].done_by, Some(press.ann));
    }

    #[tokio::test]
    async fn an_item_belongs_to_one_task_and_can_be_deleted_two_times() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database, &["Spine", "Barcode"]).await;
        let (pool, task) = (&database.pool, press.task.id);
        let other = NewTask {
            title: "Order the paper".to_owned(),
            ..NewTask::default()
        };
        let other = create_task(pool, press.project, press.ann, &other)
            .await
            .unwrap();
        let item = press.task.checklist.as_ref().unwrap()[0].id;

        let elsewhere = change(pool, other.id, item, press.ann, &done(true)).await;
        assert!(matches!(elsewhere, Err(WorkError::NotFound)));
        assert_eq!(texts(&delete(pool, other.id, item).await.unwrap()), [""; 0]);

        assert_eq!(texts(&delete(pool, task, item).await.unwrap()), ["Barcode"]);
        assert_eq!(texts(&delete(pool, task, item).await.unwrap()), ["Barcode"]);
    }

    #[tokio::test]
    async fn a_checklist_has_at_most_100_items_with_a_text() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database, &["Page"; MAX_ITEMS]).await;

        let more = add(&database.pool, press.task.id, "One more").await;

        assert!(matches!(more, Err(WorkError::LongChecklist)));
        let empty = add(&database.pool, press.task.id, "  ").await;
        assert!(matches!(empty, Err(WorkError::InvalidItem)));
        let long = vec!["Page".to_owned(); MAX_ITEMS + 1];
        assert!(matches!(parse_items(&long), Err(WorkError::LongChecklist)));
    }
}
