//! Requests to an administrator for a function that the role of a person does not have.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::live::{PERMISSION_PROTOCOL, ServerMessage};
use presswork_api::{
    ApiError, AuditAction, MAX_REASON_CHARACTERS, NewPermissionRequest, NotificationKind,
    Permission, PermissionAnswer, PermissionDecision, PermissionState,
};
use presswork_domain::Action;
use sqlx::PgPool;
use uuid::Uuid;

use crate::claude;
use crate::http::{Caller, HttpError};
use crate::notifications;
use crate::routes::{AppState, authorize, note, project_organization};

const ANSWERED: &str = "An administrator answered this request before.";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/projects/{id}/permissions", get(list_permissions))
        .route(
            "/api/v1/projects/{id}/permission-requests",
            post(request_permission),
        )
        .route(
            "/api/v1/permission-requests/{id}/answer",
            post(answer_permission_request),
        )
}

#[utoipa::path(
    get,
    path = "/api/v1/projects/{id}/permissions",
    tag = "permissions",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    responses(
        (status = 200, description = "The functions that a person can ask for, and if the user can use them in this project now.", body = [PermissionState]),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn list_permissions(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<PermissionState>>, HttpError> {
    let organization = project_organization(&state, id).await?;
    authorize(&state, organization, signed.user_id, Action::ReadProjects).await?;
    let mut found = Vec::new();
    for permission in Permission::ALL {
        found.push(state_of(&state, organization, id, signed.user_id, permission).await?);
    }
    Ok(Json(found))
}

#[utoipa::path(
    post,
    path = "/api/v1/projects/{id}/permission-requests",
    tag = "permissions",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    request_body = NewPermissionRequest,
    responses(
        (status = 200, description = "What the user can do now. The administrators get the request in their inbox. A second request does nothing while the first one waits, or while the user has the permission.", body = PermissionState),
        (status = 400, description = "The server does not know the permission, or the reason has more than 500 characters.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn request_permission(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewPermissionRequest>,
) -> Result<Json<PermissionState>, HttpError> {
    let organization = project_organization(&state, id).await?;
    authorize(&state, organization, signed.user_id, Action::ReadProjects).await?;
    let NewPermissionRequest { permission, reason } = request;
    let reason = reason.trim();
    if permission == Permission::Unknown {
        return Err(HttpError::Invalid(
            "The server does not know this permission.".to_owned(),
        ));
    }
    if reason.chars().count() > MAX_REASON_CHARACTERS {
        return Err(HttpError::Invalid(format!(
            "The reason has more than {MAX_REASON_CHARACTERS} characters."
        )));
    }
    let user = signed.user_id;
    let now = state_of(&state, organization, id, user, permission).await?;
    if !now.allowed
        && let Some(request) = ask(&state.database, id, user, permission, reason)
            .await
            .map_err(internal)?
    {
        let administrators = administrators(&state.database, organization)
            .await
            .map_err(internal)?;
        tell(
            &state,
            request,
            user,
            NotificationKind::PermissionRequested,
            &administrators,
        )
        .await;
        log(&state, request, user, AuditAction::PermissionRequested).await;
    }
    let after = state_of(&state, organization, id, user, permission).await?;
    Ok(Json(after))
}

#[utoipa::path(
    post,
    path = "/api/v1/permission-requests/{id}/answer",
    tag = "permissions",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the request.")),
    request_body = PermissionDecision,
    responses(
        (status = 204, description = "The person gets the answer in the inbox."),
        (status = 403, description = "Only an administrator can answer a request.", body = ApiError),
        (status = 404, description = "The request does not exist for this user.", body = ApiError),
        (status = 409, description = "An administrator answered this request before.", body = ApiError)
    )
)]
pub(crate) async fn answer_permission_request(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(decision): Json<PermissionDecision>,
) -> Result<StatusCode, HttpError> {
    let about = about(&state.database, id)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    let administrator = signed.user_id;
    authorize(
        &state,
        about.organization,
        administrator,
        Action::AnswerRequests,
    )
    .await?;
    if !answer(&state.database, id, administrator, decision.answer)
        .await
        .map_err(internal)?
    {
        return Err(HttpError::Conflict(ANSWERED.to_owned()));
    }
    tell(
        &state,
        id,
        administrator,
        NotificationKind::PermissionAnswered,
        &[about.person],
    )
    .await;
    let action = if decision.answer == PermissionAnswer::Refused {
        AuditAction::PermissionRefused
    } else {
        AuditAction::PermissionAllowed
    };
    log(&state, id, administrator, action).await;
    Ok(StatusCode::NO_CONTENT)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "map_err gives the error by value"
)]
fn internal(error: sqlx::Error) -> HttpError {
    HttpError::Internal(error.to_string())
}

fn action_of(permission: Permission) -> Option<Action> {
    match permission {
        Permission::SeePrice => Some(Action::SeePrice),
        Permission::UseClaude => Some(Action::UseClaude),
        Permission::Unknown => None,
    }
}

/// Whether the role of the person, or an administrator, permits the function now.
pub(crate) async fn state_of(
    state: &AppState,
    organization: Uuid,
    project: Uuid,
    user: Uuid,
    permission: Permission,
) -> Result<PermissionState, HttpError> {
    let of_role = match action_of(permission) {
        Some(action) => authorize(state, organization, user, action).await,
        None => Err(HttpError::Forbidden),
    };
    let always = PermissionState {
        permission,
        allowed: true,
        until: None,
        requested: false,
    };
    match of_role {
        Ok(()) => Ok(always),
        Err(HttpError::Forbidden)
            if permission == Permission::UseClaude
                && claude::is_permitted(&state.database, organization, user)
                    .await
                    .map_err(internal)? =>
        {
            Ok(always)
        }
        Err(HttpError::Forbidden) => given(&state.database, project, user, permission)
            .await
            .map_err(internal),
        Err(error) => Err(error),
    }
}

async fn given(
    pool: &PgPool,
    project: Uuid,
    user: Uuid,
    permission: Permission,
) -> Result<PermissionState, sqlx::Error> {
    let (until, requested): (Option<SqlTimestamp>, bool) = sqlx::query_as(
        "SELECT max(ends_at) FILTER (WHERE ends_at > now()), \
         COALESCE(bool_or(answer IS NULL), false) FROM permission_requests \
         WHERE project_id = $1 AND user_id = $2 AND permission = $3",
    )
    .bind(project)
    .bind(user)
    .bind(permission.as_str())
    .fetch_one(pool)
    .await?;
    let until = until.map(jiff_sqlx::Timestamp::to_jiff);
    Ok(PermissionState {
        permission,
        allowed: until.is_some(),
        until,
        requested,
    })
}

/// Gives no ID if an earlier request of the person waits.
async fn ask(
    pool: &PgPool,
    project: Uuid,
    user: Uuid,
    permission: Permission,
    reason: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO permission_requests (id, project_id, user_id, permission, reason) \
         VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (project_id, user_id, permission) WHERE answer IS NULL DO NOTHING \
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(project)
    .bind(user)
    .bind(permission.as_str())
    .bind(reason)
    .fetch_optional(pool)
    .await
}

/// Gives false if the request has an answer.
async fn answer(
    pool: &PgPool,
    request: Uuid,
    administrator: Uuid,
    answer: PermissionAnswer,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE permission_requests SET answer = $2, answered_by = $3, answered_at = now(), \
         ends_at = now() + make_interval(days => $4) WHERE id = $1 AND answer IS NULL",
    )
    .bind(request)
    .bind(answer.as_str())
    .bind(administrator)
    .bind(answer.days())
    .execute(pool)
    .await?;
    Ok(changed.rows_affected() > 0)
}

struct About {
    organization: Uuid,
    person: Uuid,
    person_name: String,
    project_name: String,
    permission: Permission,
}

async fn about(pool: &PgPool, request: Uuid) -> Result<Option<About>, sqlx::Error> {
    let row: Option<(Uuid, Uuid, String, String, String)> = sqlx::query_as(
        "SELECT projects.organization_id, users.id, users.name, projects.name, \
         permission_requests.permission FROM permission_requests \
         JOIN projects ON projects.id = permission_requests.project_id \
         JOIN users ON users.id = permission_requests.user_id \
         WHERE permission_requests.id = $1",
    )
    .bind(request)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(
        |(organization, person, person_name, project_name, permission)| About {
            organization,
            person,
            person_name,
            project_name,
            permission: Permission::parse(&permission),
        },
    ))
}

async fn administrators(pool: &PgPool, organization: Uuid) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT user_id FROM memberships \
         WHERE organization_id = $1 AND role = 'administrator' ORDER BY user_id",
    )
    .bind(organization)
    .fetch_all(pool)
    .await
}

async fn tell(
    state: &AppState,
    request: Uuid,
    actor: Uuid,
    kind: NotificationKind,
    recipients: &[Uuid],
) {
    match notifications::notify_permission(&state.database, request, actor, kind, recipients).await
    {
        Ok(sent) => {
            for (user, notification) in sent {
                let message = ServerMessage::Notified {
                    notification: Box::new(notification),
                };
                state
                    .hub
                    .tell_user_since(user, PERMISSION_PROTOCOL, &message)
                    .await;
            }
        }
        Err(error) => tracing::error!(%error, "The server cannot store a notification"),
    }
}

/// The audit log keeps the person and the function, and the project in the details.
async fn log(state: &AppState, request: Uuid, actor: Uuid, action: AuditAction) {
    match about(&state.database, request).await {
        Ok(Some(about)) => {
            let detail = format!("{}: {}", about.permission.as_str(), about.project_name);
            note(
                state,
                about.organization,
                Some(actor),
                action,
                &about.person_name,
                &detail,
            )
            .await;
        }
        Ok(None) => {}
        Err(error) => tracing::error!(%error, "The server cannot read a request"),
    }
}
