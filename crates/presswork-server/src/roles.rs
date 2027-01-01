//! The roles of an organization, and the projects that an administrator assigned to a person.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, put};
use axum::{Json, Router};
use presswork_api::{
    ApiError, AuditAction, MAX_ROLE_NAME_CHARACTERS, Member, NewRole, OrganizationRole, Permission,
    RoleEdit,
};
use presswork_domain::Action;
use sqlx::PgPool;
use uuid::Uuid;

use crate::access::{self, authorize, authorize_project, internal};
use crate::http::{Caller, HttpError};
use crate::routes::{AppState, note};
use crate::work;

const IN_USE: &str = "Give the members and the open invites of this role a different role first.";
const STANDARD: &str = "New members get this role, so the organization must keep it.";
const NAME_TAKEN: &str = "The organization has a role with this name.";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/organizations/{id}/roles",
            get(list_roles).post(create_role),
        )
        .route("/api/v1/roles/{id}", patch(edit_role).delete(delete_role))
        .route("/api/v1/projects/{id}/members", get(list_project_members))
        .route(
            "/api/v1/projects/{id}/members/{user}",
            put(assign_project).delete(unassign_project),
        )
        .route(
            "/api/v1/organizations/{id}/memberships/{user}/projects",
            get(list_assigned_projects),
        )
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/roles",
    tag = "roles",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The roles for members. The standard role comes first, and the others are in name order.", body = [OrganizationRole]),
        (status = 403, description = "Only administrators see the roles.", body = ApiError),
        (status = 404, description = "The organization does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn list_roles(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<OrganizationRole>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    Ok(Json(roles(&state.database, id).await.map_err(internal)?))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/roles",
    tag = "roles",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = NewRole,
    responses(
        (status = 201, description = "The new role.", body = OrganizationRole),
        (status = 400, description = "The name is not valid, or the server does not know a permission.", body = ApiError),
        (status = 403, description = "Only administrators make roles.", body = ApiError),
        (status = 404, description = "The organization does not exist for this user.", body = ApiError),
        (status = 409, description = "The organization has a role with this name.", body = ApiError)
    )
)]
pub(crate) async fn create_role(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewRole>,
) -> Result<(StatusCode, Json<OrganizationRole>), HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    let name = parse_name(&request.name)?;
    let permissions: Vec<Permission> = request.permissions.iter().collect();
    let role = OrganizationRole {
        id: Uuid::now_v7(),
        name: name.to_owned(),
        permissions: request.permissions,
        standard: false,
        members: 0,
    };
    sqlx::query(
        "INSERT INTO roles (id, organization_id, name, permissions) VALUES ($1, $2, $3, $4)",
    )
    .bind(role.id)
    .bind(id)
    .bind(name)
    .bind(names(&permissions)?)
    .execute(&state.database)
    .await
    .map_err(name_taken)?;
    let actor = Some(signed.user_id);
    note(&state, id, actor, AuditAction::RoleMade, name, "").await;
    Ok((StatusCode::CREATED, Json(role)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/roles/{id}",
    tag = "roles",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the role.")),
    request_body = RoleEdit,
    responses(
        (status = 200, description = "The changed role. A change of the permissions applies at once, also to the live connections of the members.", body = OrganizationRole),
        (status = 400, description = "The name is not valid, or the server does not know a permission.", body = ApiError),
        (status = 403, description = "Only administrators change roles.", body = ApiError),
        (status = 404, description = "The role does not exist for this user.", body = ApiError),
        (status = 409, description = "The organization has a role with this name.", body = ApiError)
    )
)]
pub(crate) async fn edit_role(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(edit): Json<RoleEdit>,
) -> Result<Json<OrganizationRole>, HttpError> {
    let organization = role_organization(&state, id, signed.user_id).await?;
    let name = edit.name.as_deref().map(parse_name).transpose()?;
    sqlx::query(
        "UPDATE roles SET name = COALESCE($2, name), permissions = ARRAY(\
         SELECT unnest(permissions || $3) EXCEPT SELECT unnest($4)) WHERE id = $1",
    )
    .bind(id)
    .bind(name)
    .bind(names(&edit.allow)?)
    .bind(names(&edit.refuse)?)
    .execute(&state.database)
    .await
    .map_err(name_taken)?;
    let role = roles(&state.database, organization)
        .await
        .map_err(internal)?
        .into_iter()
        .find(|role| role.id == id)
        .ok_or(HttpError::NotFound)?;
    if !edit.allow.is_empty() || !edit.refuse.is_empty() {
        let persons = persons_with(&state.database, id).await.map_err(internal)?;
        state.hub.recheck(&persons, organization).await;
    }
    let actor = Some(signed.user_id);
    let action = AuditAction::RoleEdited;
    note(&state, organization, actor, action, &role.name, "").await;
    Ok(Json(role))
}

#[utoipa::path(
    delete,
    path = "/api/v1/roles/{id}",
    tag = "roles",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the role.")),
    responses(
        (status = 204, description = "The organization does not have the role now."),
        (status = 403, description = "Only administrators delete roles.", body = ApiError),
        (status = 404, description = "The role does not exist for this user.", body = ApiError),
        (status = 409, description = "A member or an open invite has this role, or it is the standard role.", body = ApiError)
    )
)]
pub(crate) async fn delete_role(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    let organization = role_organization(&state, id, signed.user_id).await?;
    let name = remove(&state.database, id).await?;
    let actor = Some(signed.user_id);
    let action = AuditAction::RoleDeleted;
    note(&state, organization, actor, action, &name, "").await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/projects/{id}/members",
    tag = "roles",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    responses(
        (status = 200, description = "The members who see the project, in name order. Only they can get its tasks and its tickets.", body = [Member]),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn list_project_members(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Member>>, HttpError> {
    authorize_project(&state, id, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(work::project_members(&state.database, id).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/memberships/{user}/projects",
    tag = "roles",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("user" = Uuid, Path, description = "The ID of the member.")
    ),
    responses(
        (status = 200, description = "The IDs of the projects that an administrator assigned to the member. A member whose role sees all projects also sees the others.", body = [Uuid]),
        (status = 403, description = "Only administrators see the assigned projects.", body = ApiError),
        (status = 404, description = "The organization does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn list_assigned_projects(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, user)): Path<(Uuid, Uuid)>,
) -> Result<Json<Vec<Uuid>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    let projects = sqlx::query_scalar(
        "SELECT projects.id FROM project_members \
         JOIN projects ON projects.id = project_members.project_id \
         WHERE projects.organization_id = $1 AND project_members.user_id = $2 \
         ORDER BY projects.name, projects.id",
    )
    .bind(id)
    .bind(user)
    .fetch_all(&state.database)
    .await
    .map_err(internal)?;
    Ok(Json(projects))
}

#[utoipa::path(
    put,
    path = "/api/v1/projects/{id}/members/{user}",
    tag = "roles",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the project."),
        ("user" = Uuid, Path, description = "The ID of a member of the organization.")
    ),
    responses(
        (status = 204, description = "The member sees the project now, with each role."),
        (status = 403, description = "Only administrators assign projects.", body = ApiError),
        (status = 404, description = "The project does not exist for this user, or the person is not a member.", body = ApiError)
    )
)]
pub(crate) async fn assign_project(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, user)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, HttpError> {
    let organization = authorize_project(&state, id, signed.user_id, Action::ManageMembers).await?;
    let is_member = access::rights(&state.database, organization, user)
        .await
        .map_err(internal)?
        .is_some();
    if !is_member {
        return Err(HttpError::NotFound);
    }
    let change = "INSERT INTO project_members (project_id, user_id) VALUES ($1, $2) \
                  ON CONFLICT DO NOTHING";
    let assignment = Assignment {
        organization,
        project: id,
        user,
    };
    let action = AuditAction::ProjectAssigned;
    assignment
        .change(&state, signed.user_id, change, action)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/api/v1/projects/{id}/members/{user}",
    tag = "roles",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the project."),
        ("user" = Uuid, Path, description = "The ID of a member of the organization.")
    ),
    responses(
        (status = 204, description = "The member sees the project only if the role sees all projects."),
        (status = 403, description = "Only administrators assign projects.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn unassign_project(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, user)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, HttpError> {
    let organization = authorize_project(&state, id, signed.user_id, Action::ManageMembers).await?;
    let change = "DELETE FROM project_members WHERE project_id = $1 AND user_id = $2";
    let assignment = Assignment {
        organization,
        project: id,
        user,
    };
    let action = AuditAction::ProjectUnassigned;
    assignment
        .change(&state, signed.user_id, change, action)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

struct Assignment {
    organization: Uuid,
    project: Uuid,
    user: Uuid,
}

impl Assignment {
    async fn change(
        &self,
        state: &AppState,
        actor: Uuid,
        query: &'static str,
        action: AuditAction,
    ) -> Result<(), HttpError> {
        let changed = sqlx::query(query)
            .bind(self.project)
            .bind(self.user)
            .execute(&state.database)
            .await
            .map_err(internal)?
            .rows_affected();
        if changed == 0 {
            return Ok(());
        }
        state.hub.recheck(&[self.user], self.organization).await;
        let (person, project): (String, String) = sqlx::query_as(
            "SELECT users.name, projects.name FROM users, projects \
             WHERE users.id = $1 AND projects.id = $2",
        )
        .bind(self.user)
        .bind(self.project)
        .fetch_one(&state.database)
        .await
        .map_err(internal)?;
        let organization = self.organization;
        note(state, organization, Some(actor), action, &person, &project).await;
        Ok(())
    }
}

/// The organization of the role, if the person can manage its roles.
async fn role_organization(state: &AppState, role: Uuid, user: Uuid) -> Result<Uuid, HttpError> {
    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM roles WHERE id = $1")
        .bind(role)
        .fetch_optional(&state.database)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    authorize(state, organization, user, Action::ManageMembers).await?;
    Ok(organization)
}

type RoleRow = (Uuid, String, Vec<String>, bool, i64);

async fn roles(pool: &PgPool, organization: Uuid) -> Result<Vec<OrganizationRole>, sqlx::Error> {
    let rows: Vec<RoleRow> = sqlx::query_as(
        "SELECT roles.id, roles.name, roles.permissions, roles.standard, \
         (SELECT count(*) FROM member_rights WHERE member_rights.role_id = roles.id) \
         FROM roles WHERE roles.organization_id = $1 \
         ORDER BY roles.standard DESC, lower(roles.name)",
    )
    .bind(organization)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, name, permissions, standard, members)| OrganizationRole {
                id,
                name,
                permissions: access::permissions_of(&permissions),
                standard,
                members,
            },
        )
        .collect())
}

async fn persons_with(pool: &PgPool, role: Uuid) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT user_id FROM member_rights WHERE role_id = $1")
        .bind(role)
        .fetch_all(pool)
        .await
}

/// Removes a role that nobody has, and gives its name.
async fn remove(pool: &PgPool, role: Uuid) -> Result<String, HttpError> {
    let mut transaction = pool.begin().await.map_err(internal)?;
    // The lock stops a new member or a new invite with this role until the end.
    let (name, standard): (String, bool) =
        sqlx::query_as("SELECT name, standard FROM roles WHERE id = $1 FOR UPDATE")
            .bind(role)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(internal)?
            .ok_or(HttpError::NotFound)?;
    if standard {
        return Err(HttpError::Conflict(STANDARD.to_owned()));
    }
    let in_use: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM memberships WHERE role_id = $1) \
         OR EXISTS (SELECT FROM invites WHERE role_id = $1 AND used_at IS NULL \
          AND expires_at > now())",
    )
    .bind(role)
    .fetch_one(&mut *transaction)
    .await
    .map_err(internal)?;
    if in_use {
        return Err(HttpError::Conflict(IN_USE.to_owned()));
    }
    sqlx::query("DELETE FROM roles WHERE id = $1")
        .bind(role)
        .execute(&mut *transaction)
        .await
        .map_err(internal)?;
    transaction.commit().await.map_err(internal)?;
    Ok(name)
}

fn parse_name(name: &str) -> Result<&str, HttpError> {
    let name = name.trim();
    if (1..=MAX_ROLE_NAME_CHARACTERS).contains(&name.chars().count())
        && !name.chars().any(char::is_control)
    {
        Ok(name)
    } else {
        Err(HttpError::Invalid(format!(
            "A role name must have 1 to {MAX_ROLE_NAME_CHARACTERS} characters and no line breaks."
        )))
    }
}

fn names(permissions: &[Permission]) -> Result<Vec<&'static str>, HttpError> {
    if permissions.contains(&Permission::Unknown) {
        return Err(HttpError::Invalid(
            "The server does not know a permission of this request.".to_owned(),
        ));
    }
    Ok(permissions
        .iter()
        .map(|permission| permission.as_str())
        .collect())
}

fn name_taken(error: sqlx::Error) -> HttpError {
    match error.as_database_error() {
        Some(problem) if problem.is_unique_violation() => {
            HttpError::Conflict(NAME_TAKEN.to_owned())
        }
        _ => internal(error),
    }
}
