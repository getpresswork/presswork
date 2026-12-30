//! The templates of an organization: the usual tasks of a publication.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{ApiError, NewTaskTemplate, NewTasks, Task, TaskTemplate, TemplateStep};
use presswork_domain::Action;
use sqlx::PgPool;
use sqlx::types::Json as SqlJson;
use uuid::Uuid;

use crate::checklists::parse_items;
use crate::http::{Caller, HttpError};
use crate::routes::{AppState, authorize, tell_assigned};
use crate::work::{self, MAX_NEW_TASKS, WorkError, check_description, parse_title};

const COLUMNS: &str = "id, organization_id, name, steps, updated_at";
const TAKEN: &str = "The organization has a template with this name.";

type Row = (Uuid, Uuid, String, SqlJson<Vec<TemplateStep>>, SqlTimestamp);

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/organizations/{id}/task-templates",
            get(list_task_templates).post(create_task_template),
        )
        .route(
            "/api/v1/task-templates/{id}",
            put(replace_task_template).delete(delete_task_template),
        )
        .route("/api/v1/projects/{id}/tasks/batch", post(create_tasks))
}

#[utoipa::path(
    post,
    path = "/api/v1/projects/{id}/tasks/batch",
    tag = "tasks",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the project."),
        ("Idempotency-Key" = Option<Uuid>, Header, description = "A UUID of your own. If you send the same request again with this key, the server makes no second item, and gives the first answer. The server keeps a key for 30 days.")
    ),
    request_body = NewTasks,
    responses(
        (status = 201, description = "The new tasks in the sequence of the request. The server makes all of them, or none.", body = [Task]),
        (status = 400, description = "A task is not valid, or the number of tasks is not from 1 to 200.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn create_tasks(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewTasks>,
) -> Result<(StatusCode, Json<Vec<Task>>), HttpError> {
    let organization = work::project_organization(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(&state, organization, signed.user_id, Action::WriteTasks).await?;
    let made = work::create_tasks(&state.database, id, signed.user_id, &request.tasks).await?;
    for task in &made {
        tell_assigned(&state, task, None, signed.user_id).await;
    }
    Ok((StatusCode::CREATED, Json(made)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/task-templates",
    tag = "tasks",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The task templates of the organization, in the sequence of their names.", body = [TaskTemplate]),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn list_task_templates(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<TaskTemplate>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(list(&state.database, id).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/task-templates",
    tag = "tasks",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = NewTaskTemplate,
    responses(
        (status = 201, description = "The new template.", body = TaskTemplate),
        (status = 400, description = "The name or a task is not valid, or the template has more than 200 tasks.", body = ApiError),
        (status = 403, description = "Only an administrator can make a template.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError),
        (status = 409, description = "The organization has a template with this name.", body = ApiError)
    )
)]
pub(crate) async fn create_task_template(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewTaskTemplate>,
) -> Result<(StatusCode, Json<TaskTemplate>), HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageProjects).await?;
    let template = create(&state.database, id, &request)
        .await
        .map_err(refusal)?;
    Ok((StatusCode::CREATED, Json(template)))
}

#[utoipa::path(
    put,
    path = "/api/v1/task-templates/{id}",
    tag = "tasks",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the template.")),
    request_body = NewTaskTemplate,
    responses(
        (status = 200, description = "The template with its new name and tasks. The tasks that persons made with it before do not change.", body = TaskTemplate),
        (status = 400, description = "The name or a task is not valid, or the template has more than 200 tasks.", body = ApiError),
        (status = 403, description = "Only an administrator can change a template.", body = ApiError),
        (status = 404, description = "The template does not exist for this user.", body = ApiError),
        (status = 409, description = "The organization has a template with this name.", body = ApiError)
    )
)]
pub(crate) async fn replace_task_template(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewTaskTemplate>,
) -> Result<Json<TaskTemplate>, HttpError> {
    may_manage(&state, id, signed.user_id).await?;
    let template = replace(&state.database, id, &request)
        .await
        .map_err(refusal)?;
    Ok(Json(template))
}

#[utoipa::path(
    delete,
    path = "/api/v1/task-templates/{id}",
    tag = "tasks",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the template.")),
    responses(
        (status = 204, description = "The template is deleted. The tasks that persons made with it stay."),
        (status = 403, description = "Only an administrator can delete a template.", body = ApiError),
        (status = 404, description = "The template does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn delete_task_template(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    may_manage(&state, id, signed.user_id).await?;
    delete(&state.database, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn may_manage(state: &AppState, template: Uuid, user: Uuid) -> Result<(), HttpError> {
    let organization = organization_of(&state.database, template)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(state, organization, user, Action::ManageProjects).await?;
    Ok(())
}

fn refusal(error: WorkError) -> HttpError {
    match error {
        WorkError::Database(sqlx::Error::Database(refused)) if refused.is_unique_violation() => {
            HttpError::Conflict(TAKEN.to_owned())
        }
        error => error.into(),
    }
}

fn template((id, organization_id, name, SqlJson(steps), updated): Row) -> TaskTemplate {
    TaskTemplate {
        id,
        organization_id,
        name,
        steps,
        updated_at: updated.to_jiff(),
    }
}

/// The name and the tasks without the space around their texts.
fn check(new: &NewTaskTemplate) -> Result<(&str, Vec<TemplateStep>), WorkError> {
    let name = parse_title(&new.name)?;
    if !(1..=MAX_NEW_TASKS).contains(&new.steps.len()) {
        return Err(WorkError::TaskCount);
    }
    let steps = new
        .steps
        .iter()
        .map(|step| {
            check_description(&step.description)?;
            let checklist = parse_items(&step.checklist)?;
            Ok(TemplateStep {
                title: parse_title(&step.title)?.to_owned(),
                description: step.description.clone(),
                days_before: step.days_before,
                checklist: checklist.into_iter().map(str::to_owned).collect(),
            })
        })
        .collect::<Result<_, WorkError>>()?;
    Ok((name, steps))
}

async fn organization_of(pool: &PgPool, id: Uuid) -> Result<Option<Uuid>, WorkError> {
    Ok(
        sqlx::query_scalar("SELECT organization_id FROM task_templates WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

pub(crate) async fn list(
    pool: &PgPool,
    organization: Uuid,
) -> Result<Vec<TaskTemplate>, WorkError> {
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM task_templates WHERE organization_id = $1 ORDER BY lower(name)"
    )))
    .bind(organization)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(template).collect())
}

pub(crate) async fn create(
    pool: &PgPool,
    organization: Uuid,
    new: &NewTaskTemplate,
) -> Result<TaskTemplate, WorkError> {
    let (name, steps) = check(new)?;
    let row: Row = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO task_templates (id, organization_id, name, steps) VALUES ($1, $2, $3, $4) \
         RETURNING {COLUMNS}"
    )))
    .bind(Uuid::now_v7())
    .bind(organization)
    .bind(name)
    .bind(SqlJson(steps))
    .fetch_one(pool)
    .await?;
    Ok(template(row))
}

pub(crate) async fn replace(
    pool: &PgPool,
    id: Uuid,
    new: &NewTaskTemplate,
) -> Result<TaskTemplate, WorkError> {
    let (name, steps) = check(new)?;
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE task_templates SET name = $2, steps = $3, updated_at = now() WHERE id = $1 \
         RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(name)
    .bind(SqlJson(steps))
    .fetch_optional(pool)
    .await?;
    row.map(template).ok_or(WorkError::NotFound)
}

pub(crate) async fn delete(pool: &PgPool, id: Uuid) -> Result<(), WorkError> {
    sqlx::query("DELETE FROM task_templates WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links::create_organization;
    use crate::testing::test_database;

    fn step(title: &str, days_before: Option<u16>, checklist: &[&str]) -> TemplateStep {
        TemplateStep {
            title: title.to_owned(),
            description: String::new(),
            days_before,
            checklist: checklist.iter().map(|text| (*text).to_owned()).collect(),
        }
    }

    fn book() -> NewTaskTemplate {
        NewTaskTemplate {
            name: " Book ".to_owned(),
            steps: vec![
                step("Copyedit", Some(90), &["Spelling ", "Names"]),
                step(" Send to the printer", None, &[]),
            ],
        }
    }

    #[tokio::test]
    async fn a_template_keeps_its_tasks_in_their_sequence() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();

        let made = create(&database.pool, press.id, &book()).await.unwrap();

        assert_eq!(made.name, "Book");
        assert_eq!(
            made.steps,
            [
                step("Copyedit", Some(90), &["Spelling", "Names"]),
                step("Send to the printer", None, &[]),
            ]
        );
        assert_eq!(list(&database.pool, press.id).await.unwrap(), [made]);
    }

    #[tokio::test]
    async fn the_list_has_only_the_templates_of_the_organization_by_name() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let other = create_organization(&database.pool, "Binders Guild")
            .await
            .unwrap();
        for name in ["report", "Book", "Issue"] {
            let new = NewTaskTemplate {
                name: name.to_owned(),
                ..book()
            };
            create(&database.pool, press.id, &new).await.unwrap();
        }

        let names: Vec<String> = list(&database.pool, press.id)
            .await
            .unwrap()
            .into_iter()
            .map(|template| template.name)
            .collect();

        assert_eq!(names, ["Book", "Issue", "report"]);
        assert_eq!(list(&database.pool, other.id).await.unwrap(), []);
    }

    #[tokio::test]
    async fn a_new_text_replaces_the_name_and_the_tasks() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let made = create(&database.pool, press.id, &book()).await.unwrap();
        let new = NewTaskTemplate {
            name: "Novel".to_owned(),
            steps: vec![step("Proof", Some(20), &[])],
        };

        let replaced = replace(&database.pool, made.id, &new).await.unwrap();

        assert_eq!((replaced.id, replaced.name.as_str()), (made.id, "Novel"));
        assert_eq!(replaced.steps, new.steps);
        delete(&database.pool, made.id).await.unwrap();
        assert!(matches!(
            replace(&database.pool, made.id, &new).await,
            Err(WorkError::NotFound)
        ));
    }

    #[test]
    fn a_template_needs_a_name_and_from_1_to_200_correct_tasks() {
        let with = |steps| NewTaskTemplate {
            name: "Book".to_owned(),
            steps,
        };
        let unnamed = NewTaskTemplate {
            name: "  ".to_owned(),
            ..book()
        };

        assert!(matches!(check(&unnamed), Err(WorkError::InvalidTitle)));
        assert!(matches!(check(&with(vec![])), Err(WorkError::TaskCount)));
        let many = vec![step("Proof", None, &[]); MAX_NEW_TASKS + 1];
        assert!(matches!(check(&with(many)), Err(WorkError::TaskCount)));
        let empty_title = with(vec![step("", None, &[])]);
        assert!(matches!(check(&empty_title), Err(WorkError::InvalidTitle)));
        let empty_item = with(vec![step("Proof", None, &[" "])]);
        assert!(matches!(check(&empty_item), Err(WorkError::InvalidItem)));
    }
}
