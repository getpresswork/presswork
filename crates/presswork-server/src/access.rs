//! What a person can do and see: the switches of the role, and the assigned projects.
//!
//! The rules are in the database views of migration 47, so a query and a request agree.

use presswork_api::live::ServerMessage;
use presswork_api::{Permission, Permissions, Rights};
use presswork_domain::{Action, allowed};
use sqlx::PgPool;
use uuid::Uuid;

use crate::http::HttpError;
use crate::routes::AppState;

type RightsRow = (bool, Vec<String>);

pub(crate) fn rights_of((administrator, permissions): RightsRow) -> Rights {
    if administrator {
        Rights::Administrator
    } else {
        Rights::Member(permissions_of(&permissions))
    }
}

pub(crate) fn permissions_of(names: &[String]) -> Permissions {
    names.iter().map(|name| Permission::parse(name)).collect()
}

/// Nothing if the person is not a member.
pub(crate) async fn rights(
    pool: &PgPool,
    organization: Uuid,
    user: Uuid,
) -> Result<Option<Rights>, sqlx::Error> {
    let row: Option<RightsRow> = sqlx::query_as(
        "SELECT administrator, permissions FROM member_rights \
         WHERE organization_id = $1 AND user_id = $2",
    )
    .bind(organization)
    .bind(user)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(rights_of))
}

/// The organization of a project and the rights there. Nothing if the person does not see the
/// project, or if an administrator deleted it.
pub(crate) async fn project_rights(
    pool: &PgPool,
    project: Uuid,
    user: Uuid,
) -> Result<Option<(Uuid, Rights)>, sqlx::Error> {
    let row: Option<(Uuid, bool, Vec<String>)> = sqlx::query_as(
        "SELECT projects.organization_id, project_access.administrator, \
         project_access.permissions FROM projects \
         JOIN project_access ON project_access.project_id = projects.id \
         WHERE projects.id = $1 AND project_access.user_id = $2",
    )
    .bind(project)
    .bind(user)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(organization, administrator, permissions)| {
        (organization, rights_of((administrator, permissions)))
    }))
}

pub(crate) async fn authorize(
    state: &AppState,
    organization: Uuid,
    user: Uuid,
    action: Action,
) -> Result<(), HttpError> {
    let rights = rights(&state.database, organization, user)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    permit(&rights, action)
}

/// Gives the organization of the project. For a person who does not see the project, the answer
/// is the same as for a project that does not exist.
pub(crate) async fn authorize_project(
    state: &AppState,
    project: Uuid,
    user: Uuid,
    action: Action,
) -> Result<Uuid, HttpError> {
    let (organization, rights) = project_rights(&state.database, project, user)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    permit(&rights, action)?;
    Ok(organization)
}

fn permit(rights: &Rights, action: Action) -> Result<(), HttpError> {
    if allowed(rights, action) {
        Ok(())
    } else {
        Err(HttpError::Forbidden)
    }
}

/// The persons who see a project.
pub(crate) async fn persons_of_project(
    pool: &PgPool,
    project: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT user_id FROM project_access WHERE project_id = $1")
        .bind(project)
        .fetch_all(pool)
        .await
}

/// The members of an organization, or only those who can use one function.
pub(crate) async fn persons_of_organization(
    pool: &PgPool,
    organization: Uuid,
    permission: Option<Permission>,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT user_id FROM member_rights WHERE organization_id = $1 \
         AND (administrator OR $2::text IS NULL OR $2 = ANY (permissions))",
    )
    .bind(organization)
    .bind(permission.map(Permission::as_str))
    .fetch_all(pool)
    .await
}

pub(crate) async fn sees_project(
    pool: &PgPool,
    project: Uuid,
    user: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM project_access WHERE project_id = $1 AND user_id = $2)",
    )
    .bind(project)
    .bind(user)
    .fetch_one(pool)
    .await
}

/// Sends a message to all persons who see the project.
pub(crate) async fn tell_project(
    state: &AppState,
    project: Uuid,
    protocol: u32,
    message: &ServerMessage,
) {
    tell(
        state,
        persons_of_project(&state.database, project).await,
        protocol,
        message,
    )
    .await;
}

/// Sends a message to the members of an organization, or only to those who can use one function.
pub(crate) async fn tell_organization(
    state: &AppState,
    organization: Uuid,
    permission: Option<Permission>,
    protocol: u32,
    message: &ServerMessage,
) {
    let persons = persons_of_organization(&state.database, organization, permission).await;
    tell(state, persons, protocol, message).await;
}

async fn tell(
    state: &AppState,
    persons: Result<Vec<Uuid>, sqlx::Error>,
    protocol: u32,
    message: &ServerMessage,
) {
    match persons {
        Ok(persons) => state.hub.tell_users(&persons, protocol, message).await,
        Err(error) => tracing::error!(%error, "The members did not hear of a change"),
    }
}

pub(crate) fn internal(error: impl std::fmt::Display) -> HttpError {
    HttpError::Internal(error.to_string())
}
