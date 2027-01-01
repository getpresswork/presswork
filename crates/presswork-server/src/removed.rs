//! The projects and the packages that left the lists of an organization (D509).

use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, put};
use axum::{Json, Router};
use jiff::Timestamp;
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::live::{PROJECT_PROTOCOL, ServerMessage};
use presswork_api::{
    ApiError, AuditAction, ItemState, ItemStateChange, Removal, RemovedItems, RemovedPackage,
    RemovedProject,
};
use presswork_domain::{Action, allowed};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::access::{self, authorize, internal};
use crate::http::{Caller, HttpError};
use crate::library::Library;
use crate::packages;
use crate::routes::AppState;
use crate::{drafts, project_files, proofs, wiki};

/// The server looks for old items at its start and then each day.
const CHECK_EVERY: Duration = Duration::from_hours(24);
const OTHER_DRAFT: &str = "The package has a different draft now. Delete that draft first.";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/organizations/{id}/removed", get(list_removed))
        .route("/api/v1/projects/{id}/state", put(set_project_state))
        .route(
            "/api/v1/organizations/{id}/packages/{name}/state",
            put(set_package_state),
        )
}

pub(crate) async fn tell_projects(state: &AppState, organization: Uuid) {
    let message = ServerMessage::ProjectsChanged { organization };
    access::tell_organization(state, organization, None, PROJECT_PROTOCOL, &message).await;
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/removed",
    tag = "projects",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The archived projects and packages. An administrator also gets the deleted ones of the last year. The deleted pages of the wiki are those that the user can restore. The last change comes first.", body = RemovedItems),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn list_removed(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<RemovedItems>, HttpError> {
    let rights = access::rights(&state.database, id, signed.user_id)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)?;
    let mut items = removed(&state.database, id, signed.user_id)
        .await
        .map_err(internal)?;
    let is_visible = |state, manage, read| {
        allowed(
            &rights,
            if state == ItemState::Deleted {
                manage
            } else {
                read
            },
        )
    };
    items.projects.retain(|project| {
        let state = project.removal.state;
        is_visible(state, Action::ManageProjects, Action::ReadProjects)
    });
    items.packages.retain(|package| {
        let state = package.removal.state;
        is_visible(state, Action::ManagePackages, Action::UsePackages)
    });
    items.pages = wiki::removed(&state.database, id, signed.user_id, &rights)
        .await
        .map_err(internal)?;
    Ok(Json(items))
}

#[utoipa::path(
    put,
    path = "/api/v1/projects/{id}/state",
    tag = "projects",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    request_body = ItemStateChange,
    responses(
        (status = 204, description = "The project has the state. The server keeps a deleted project for one year."),
        (status = 403, description = "Only administrators archive, delete, and restore projects.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError),
        (status = 409, description = "The project is a draft, and its package has a different draft now.", body = ApiError)
    )
)]
pub(crate) async fn set_project_state(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(change): Json<ItemStateChange>,
) -> Result<StatusCode, HttpError> {
    let found: Option<(Uuid, String, Option<String>)> =
        sqlx::query_as("SELECT organization_id, name, package FROM all_projects WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.database)
            .await
            .map_err(internal)?;
    let (organization, name, package) = found.ok_or(HttpError::NotFound)?;
    if !access::sees_project(&state.database, id, signed.user_id)
        .await
        .map_err(internal)?
    {
        return Err(HttpError::NotFound);
    }
    authorize(&state, organization, signed.user_id, Action::ManageProjects).await?;
    if change.state == ItemState::Active
        && let Some(package) = &package
        && drafts::find(&state.database, organization, package)
            .await
            .map_err(internal)?
            .is_some_and(|draft| draft.id != id)
    {
        return Err(HttpError::Conflict(OTHER_DRAFT.to_owned()));
    }
    let mut transaction = state.database.begin().await.map_err(internal)?;
    let is_new = change_project(&mut transaction, id, change.state, signed.user_id)
        .await
        .map_err(internal)?;
    if is_new {
        let action = match change.state {
            ItemState::Active => AuditAction::ProjectRestored,
            ItemState::Archived => AuditAction::ProjectArchived,
            ItemState::Deleted => AuditAction::ProjectDeleted,
        };
        let user = Some(signed.user_id);
        crate::audit::record(&mut *transaction, organization, user, action, &name, "")
            .await
            .map_err(internal)?;
    }
    transaction.commit().await.map_err(internal)?;
    if is_new {
        tracing::info!(user = %signed.user_id, project = %id, state = change.state.as_str(), "Project state changed");
        tell_projects(&state, organization).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    path = "/api/v1/organizations/{id}/packages/{name}/state",
    tag = "packages",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("name" = String, Path, description = "The name of the package.")
    ),
    request_body = ItemStateChange,
    responses(
        (status = 204, description = "The versions have the state. The server keeps a deleted version for one year. After that, it keeps only the number, so that a different package cannot get it."),
        (status = 403, description = "Only administrators archive, delete, and restore packages.", body = ApiError),
        (status = 404, description = "The organization has no such version of the package for this user.", body = ApiError)
    )
)]
pub(crate) async fn set_package_state(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((organization, name)): Path<(Uuid, String)>,
    Json(change): Json<ItemStateChange>,
) -> Result<StatusCode, HttpError> {
    authorize(&state, organization, signed.user_id, Action::ManagePackages).await?;
    let mut transaction = state.database.begin().await.map_err(internal)?;
    let versions = change_package(
        &mut transaction,
        organization,
        &name,
        &change,
        signed.user_id,
    )
    .await
    .map_err(internal)?;
    if versions.is_empty() {
        return Err(HttpError::NotFound);
    }
    let action = match change.state {
        ItemState::Active => AuditAction::PackageRestored,
        ItemState::Archived => AuditAction::PackageArchived,
        ItemState::Deleted => AuditAction::PackageDeleted,
    };
    let user = Some(signed.user_id);
    let numbers = versions.join(", ");
    crate::audit::record(
        &mut *transaction,
        organization,
        user,
        action,
        &name,
        &numbers,
    )
    .await
    .map_err(internal)?;
    transaction.commit().await.map_err(internal)?;
    tracing::info!(user = %signed.user_id, package = name, versions = numbers, state = change.state.as_str(), "Package state changed");
    packages::tell(&state, organization).await;
    tell_projects(&state, organization).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Gives `false` if the project had this state before.
async fn change_project(
    connection: &mut PgConnection,
    project: Uuid,
    state: ItemState,
    user: Uuid,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE all_projects SET state = $2, state_at = now(), state_by = $3 \
         WHERE id = $1 AND state <> $2",
    )
    .bind(project)
    .bind(state.as_str())
    .bind(user)
    .execute(connection)
    .await?;
    Ok(changed.rows_affected() > 0)
}

/// Gives the versions that changed. Without a list of versions, a deleted version stays deleted.
/// The draft of the package leaves with the last version, and comes back with it.
pub(crate) async fn change_package(
    connection: &mut PgConnection,
    organization: Uuid,
    name: &str,
    change: &ItemStateChange,
    user: Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    if change.state == ItemState::Active {
        restore_draft(connection, organization, name, &change.versions, user).await?;
    }
    let versions: Vec<String> = sqlx::query_scalar(
        "UPDATE packages SET state = $3, state_at = now(), state_by = $4 \
         WHERE organization_id = $1 AND name = $2 AND state <> $3 AND has_files \
         AND CASE WHEN cardinality($5::text[]) = 0 THEN state <> 'deleted' \
             ELSE version = ANY($5) END \
         RETURNING version",
    )
    .bind(organization)
    .bind(name)
    .bind(change.state.as_str())
    .bind(user)
    .bind(&change.versions)
    .fetch_all(&mut *connection)
    .await?;
    if change.state != ItemState::Active {
        sqlx::query(
            "UPDATE all_projects SET state = $3, state_at = now(), state_by = $4 \
             WHERE organization_id = $1 AND package = $2 AND state NOT IN ('deleted', $3) \
             AND NOT EXISTS (SELECT 1 FROM packages \
              WHERE organization_id = $1 AND name = $2 AND state = 'active')",
        )
        .bind(organization)
        .bind(name)
        .bind(change.state.as_str())
        .bind(user)
        .execute(connection)
        .await?;
    }
    Ok(versions)
}

/// Restores the draft that left the lists at the same moment as one of the versions.
async fn restore_draft(
    connection: &mut PgConnection,
    organization: Uuid,
    name: &str,
    versions: &[String],
    user: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE all_projects SET state = 'active', state_at = now(), state_by = $4 \
         WHERE organization_id = $1 AND package = $2 AND state <> 'active' \
         AND (state, state_at) IN (SELECT state, state_at FROM packages \
          WHERE organization_id = $1 AND name = $2 \
          AND (version = ANY($3) OR cardinality($3::text[]) = 0)) \
         AND NOT EXISTS (SELECT 1 FROM projects \
          WHERE organization_id = $1 AND package = $2 AND state = 'active')",
    )
    .bind(organization)
    .bind(name)
    .bind(versions)
    .bind(user)
    .execute(connection)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct RemovalRow {
    state: String,
    state_at: SqlTimestamp,
    by_name: Option<String>,
    until: SqlTimestamp,
}

impl From<RemovalRow> for Removal {
    fn from(row: RemovalRow) -> Self {
        let state = ItemState::parse(&row.state).unwrap_or_default();
        Self {
            state,
            at: row.state_at.to_jiff(),
            by_name: row.by_name,
            until: (state == ItemState::Deleted).then(|| row.until.to_jiff()),
        }
    }
}

#[derive(sqlx::FromRow)]
struct ProjectRow {
    id: Uuid,
    name: String,
    is_draft: bool,
    #[sqlx(flatten)]
    removal: RemovalRow,
}

#[derive(sqlx::FromRow)]
struct PackageRow {
    name: String,
    versions: Vec<String>,
    #[sqlx(flatten)]
    removal: RemovalRow,
}

async fn removed(
    pool: &PgPool,
    organization: Uuid,
    user: Uuid,
) -> Result<RemovedItems, sqlx::Error> {
    let projects: Vec<ProjectRow> = sqlx::query_as(
        // A draft that left with its package comes back with it, so it is not an item of its own.
        "SELECT all_projects.id, all_projects.name, all_projects.package IS NOT NULL AS is_draft, \
         all_projects.state, all_projects.state_at, \
         users.name AS by_name, all_projects.state_at + interval '1 year' AS until \
         FROM all_projects JOIN project_access ON project_access.project_id = all_projects.id \
         LEFT JOIN users ON users.id = all_projects.state_by \
         WHERE all_projects.organization_id = $1 AND project_access.user_id = $2 \
         AND all_projects.state <> 'active' \
         AND NOT EXISTS (SELECT 1 FROM packages \
          WHERE packages.organization_id = all_projects.organization_id \
          AND packages.name = all_projects.package AND packages.state = all_projects.state \
          AND packages.state_at = all_projects.state_at) \
         ORDER BY all_projects.state_at DESC, all_projects.name, all_projects.id",
    )
    .bind(organization)
    .bind(user)
    .fetch_all(pool)
    .await?;
    let packages: Vec<PackageRow> = sqlx::query_as(
        "SELECT packages.name, array_agg(packages.version \
          ORDER BY string_to_array(packages.version, '.')::bigint[] DESC) AS versions, \
         packages.state, packages.state_at, users.name AS by_name, \
         packages.state_at + interval '1 year' AS until \
         FROM packages LEFT JOIN users ON users.id = packages.state_by \
         WHERE packages.organization_id = $1 AND packages.state <> 'active' AND packages.has_files \
         GROUP BY packages.name, packages.state, packages.state_at, users.name \
         ORDER BY packages.state_at DESC, packages.name",
    )
    .bind(organization)
    .fetch_all(pool)
    .await?;
    Ok(RemovedItems {
        projects: projects
            .into_iter()
            .map(|row| RemovedProject {
                id: row.id,
                name: row.name,
                is_draft: row.is_draft,
                removal: row.removal.into(),
            })
            .collect(),
        packages: packages
            .into_iter()
            .map(|row| RemovedPackage {
                name: row.name,
                versions: row.versions,
                removal: row.removal.into(),
            })
            .collect(),
        pages: Vec::new(),
    })
}

/// Removes the items for good that were deleted one year before `now`. Gives their number.
async fn purge(pool: &PgPool, library: &Library, now: Timestamp) -> Result<usize, sqlx::Error> {
    let projects: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM all_projects WHERE state = 'deleted' \
         AND state_at <= $1 - interval '1 year'",
    )
    .bind(SqlTimestamp::from(now))
    .fetch_all(pool)
    .await?;
    for project in &projects {
        // The files go first. If the server stops here, the next check finds the project again.
        project_files::delete_blobs(pool, library, *project).await?;
        proofs::delete_blobs(pool, library, *project).await?;
        sqlx::query("DELETE FROM all_projects WHERE id = $1 AND state = 'deleted'")
            .bind(project)
            .execute(pool)
            .await?;
    }
    let versions: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM packages WHERE state = 'deleted' AND has_files \
         AND state_at <= $1 - interval '1 year'",
    )
    .bind(SqlTimestamp::from(now))
    .fetch_all(pool)
    .await?;
    for version in &versions {
        packages::delete_blob(library, *version).await;
        sqlx::query("UPDATE packages SET has_files = false WHERE id = $1")
            .bind(version)
            .execute(pool)
            .await?;
    }
    let pages = wiki::purge(pool, now).await?;
    Ok(projects.len() + versions.len() + pages)
}

pub(crate) fn start(pool: PgPool, library: Library) {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(CHECK_EVERY);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticks.tick().await;
            match purge(&pool, &library, Timestamp::now()).await {
                Ok(0) => {}
                Ok(items) => tracing::info!(items, "Items deleted one year ago are gone for good"),
                Err(error) => tracing::warn!(%error, "The old deleted items were not removed"),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use axum::body::Bytes;
    use jiff::Span;
    use presswork_api::{Project, ProjectFile};

    use super::*;
    use crate::testing::{TestDatabase, member, test_database};
    use crate::{documents, links, work};

    struct Press {
        database: TestDatabase,
        library: Library,
        id: Uuid,
        ann: Uuid,
    }

    impl Press {
        async fn new() -> Option<Self> {
            let database = test_database().await?;
            let id = links::create_organization(&database.pool, "Field Press")
                .await
                .unwrap()
                .id;
            let ann = member(&database.pool, id, "ann@example.com", "Ann").await;
            Some(Self {
                database,
                library: Library::in_memory().unwrap(),
                id,
                ann,
            })
        }

        async fn project(&self, name: &str) -> Project {
            work::create_project(&self.database.pool, self.id, name)
                .await
                .unwrap()
        }

        async fn image(&self, project: Uuid) -> ProjectFile {
            let content = Bytes::from_static(b"png");
            let (pool, library) = (&self.database.pool, &self.library);
            project_files::put(pool, library, project, self.ann, "map.png", content)
                .await
                .unwrap()
        }

        async fn set(&self, project: Uuid, state: ItemState) -> bool {
            let mut connection = self.database.pool.acquire().await.unwrap();
            change_project(&mut connection, project, state, self.ann)
                .await
                .unwrap()
        }

        async fn publish(&self, version: &str) {
            let folder = tempfile::tempdir().unwrap();
            let manifest = format!(
                "[package]\nname = \"paper\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n"
            );
            std::fs::write(folder.path().join("typst.toml"), manifest).unwrap();
            std::fs::write(folder.path().join("lib.typ"), "#let sheet = 1").unwrap();
            let archive = presswork_package::pack(folder.path()).unwrap().1.into();
            packages::publish(
                &self.database.pool,
                &self.library,
                self.id,
                self.ann,
                archive,
            )
            .await
            .unwrap();
        }

        async fn set_package(&self, state: ItemState, versions: &[&str]) -> Vec<String> {
            let mut connection = self.database.pool.acquire().await.unwrap();
            let change = ItemStateChange {
                state,
                versions: versions.iter().map(|&version| version.into()).collect(),
            };
            let mut changed = change_package(&mut connection, self.id, "paper", &change, self.ann)
                .await
                .unwrap();
            changed.sort();
            changed
        }

        async fn versions(&self) -> Vec<(String, bool)> {
            packages::list(&self.database.pool, self.id)
                .await
                .unwrap()
                .into_iter()
                .map(|package| (package.version, package.is_archived))
                .collect()
        }

        async fn removed(&self) -> RemovedItems {
            removed(&self.database.pool, self.id, self.ann)
                .await
                .unwrap()
        }

        async fn projects(&self) -> Vec<Project> {
            work::projects(&self.database.pool, self.id, self.ann)
                .await
                .unwrap()
        }

        async fn purge_after(&self, time: Span) -> usize {
            let now = Timestamp::now()
                .to_zoned_datetime(jiff::tz::TimeZone::UTC)
                .checked_add(time)
                .unwrap()
                .timestamp();
            purge(&self.database.pool, &self.library, now)
                .await
                .unwrap()
        }
    }

    #[tokio::test]
    async fn an_archived_project_leaves_the_list_and_stays_open_for_its_team() {
        let Some(press) = Press::new().await else {
            return;
        };
        let notes = press.project("Field Notes").await;
        let atlas = press.project("Atlas").await;

        assert!(press.set(notes.id, ItemState::Archived).await);
        assert!(!press.set(notes.id, ItemState::Archived).await);

        assert_eq!(press.projects().await, [atlas]);
        let pool = &press.database.pool;
        let organization = work::project_organization(pool, notes.id).await.unwrap();
        assert_eq!(organization, Some(press.id));
        let removed = press.removed().await.projects;
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].name, "Field Notes");
        assert_eq!(removed[0].removal.state, ItemState::Archived);
        assert_eq!(removed[0].removal.by_name.as_deref(), Some("Ann"));
        assert_eq!(removed[0].removal.until, None);
    }

    #[tokio::test]
    async fn a_restored_project_has_all_its_files() {
        let Some(press) = Press::new().await else {
            return;
        };
        let pool = &press.database.pool;
        let notes = press.project("Field Notes").await;
        let text = documents::create_document(pool, notes.id, press.ann, "main.typ")
            .await
            .unwrap();
        let image = press.image(notes.id).await;

        press.set(notes.id, ItemState::Deleted).await;

        assert_eq!(press.projects().await, []);
        let organization = work::project_organization(pool, notes.id).await.unwrap();
        assert_eq!(organization, None);
        let project = documents::document_project(pool, text.id).await.unwrap();
        assert_eq!(project, None);
        let removal = press.removed().await.projects.remove(0).removal;
        let kept = removal.until.unwrap().duration_since(removal.at);
        assert!((365..=366).contains(&(kept.as_hours() / 24)), "{kept:?}");
        assert_eq!(press.purge_after(Span::new().months(11)).await, 0);

        press.set(notes.id, ItemState::Active).await;

        assert_eq!(press.projects().await, std::slice::from_ref(&notes));
        assert_eq!(documents::documents(pool, notes.id).await.unwrap(), [text]);
        let content = project_files::content(&press.library, image.id).await;
        assert_eq!(content.unwrap().as_ref(), b"png");
        assert_eq!(press.removed().await, RemovedItems::default());
    }

    #[tokio::test]
    async fn one_year_after_the_deletion_a_project_and_its_files_are_gone() {
        let Some(press) = Press::new().await else {
            return;
        };
        let notes = press.project("Field Notes").await;
        let atlas = press.project("Atlas").await;
        let image = press.image(notes.id).await;
        press.set(notes.id, ItemState::Deleted).await;
        press.set(atlas.id, ItemState::Archived).await;

        assert_eq!(press.purge_after(Span::new().years(1).days(1)).await, 1);

        assert!(!press.set(notes.id, ItemState::Active).await);
        let content = project_files::content(&press.library, image.id).await;
        assert!(content.is_err());
        let left = press.removed().await.projects;
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].name, "Atlas");
    }

    #[tokio::test]
    async fn an_archived_package_stays_in_the_list_with_a_mark_until_it_has_a_new_version() {
        let Some(press) = Press::new().await else {
            return;
        };
        press.publish("1.0.0").await;
        press.publish("1.1.0").await;

        let changed = press.set_package(ItemState::Archived, &[]).await;

        assert_eq!(changed, ["1.0.0", "1.1.0"]);
        let marked = |version: &str| (version.to_owned(), true);
        assert_eq!(press.versions().await, [marked("1.1.0"), marked("1.0.0")]);
        let removed = press.removed().await.packages;
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].versions, ["1.1.0", "1.0.0"]);

        press.publish("1.2.0").await;

        assert!(press.versions().await.iter().all(|(_, archived)| !archived));
        assert_eq!(press.removed().await, RemovedItems::default());
    }

    #[tokio::test]
    async fn a_deleted_version_comes_back_with_its_files_for_one_year() {
        let Some(press) = Press::new().await else {
            return;
        };
        press.publish("1.0.0").await;
        press.publish("1.1.0").await;
        press.set_package(ItemState::Deleted, &["1.0.0"]).await;
        press.set_package(ItemState::Deleted, &[]).await;

        assert_eq!(press.versions().await, []);
        assert_eq!(press.set_package(ItemState::Active, &[]).await, [""; 0]);
        let removed = press.removed().await.packages;
        assert_eq!(removed[0].versions, ["1.1.0"]);
        assert_eq!(removed[1].versions, ["1.0.0"]);
        assert_eq!(
            press.set_package(ItemState::Active, &["1.1.0"]).await,
            ["1.1.0"]
        );
        assert_eq!(press.versions().await, [("1.1.0".to_owned(), false)]);

        assert_eq!(press.purge_after(Span::new().years(1).days(1)).await, 1);

        let again = press.set_package(ItemState::Active, &["1.0.0"]).await;
        assert_eq!(again, [""; 0]);
        assert_eq!(press.removed().await, RemovedItems::default());
        assert_eq!(press.versions().await, [("1.1.0".to_owned(), false)]);
    }
}
