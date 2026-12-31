//! The Typst packages that an organization keeps on its server.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use jiff_sqlx::Timestamp as SqlTimestamp;
use object_store::path::Path as BlobPath;
use object_store::{ObjectStoreExt, PutPayload};
use presswork_api::live::{PACKAGE_PROTOCOL, ServerMessage};
use presswork_api::{ApiError, AuditAction, ItemState, ItemStateChange, TeamPackage};
use presswork_domain::Action;
use presswork_package::{MAX_ARCHIVE_BYTES, Manifest};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::http::{Caller, HttpError};
use crate::library::Library;
use crate::project_files::hex;
use crate::removed::{change_package, tell_projects};
use crate::routes::{AppState, authorize};
use crate::{audit, drafts};

const COLUMNS: &str = "packages.id, packages.organization_id, packages.name, packages.version, \
     packages.description, packages.authors, packages.license, packages.repository, \
     packages.compiler, packages.size, packages.sha256, users.name AS published_by_name, \
     packages.published_at, packages.state";
const TAKEN: &str = "The server has this version of the package, and its files are different. \
     Give the package a new version number.";

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    organization_id: Uuid,
    name: String,
    version: String,
    description: Option<String>,
    authors: Vec<String>,
    license: Option<String>,
    repository: Option<String>,
    compiler: Option<String>,
    size: i64,
    sha256: Vec<u8>,
    published_by_name: Option<String>,
    published_at: SqlTimestamp,
    state: String,
}

impl From<Row> for TeamPackage {
    fn from(row: Row) -> Self {
        Self {
            id: row.id,
            organization_id: row.organization_id,
            name: row.name,
            version: row.version,
            description: row.description,
            authors: row.authors,
            license: row.license,
            repository: row.repository,
            compiler: row.compiler,
            size: u64::try_from(row.size).unwrap_or_default(),
            sha256: hex(&row.sha256),
            published_by_name: row.published_by_name,
            published_at: row.published_at.to_jiff(),
            is_archived: ItemState::parse(&row.state) == Some(ItemState::Archived),
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct Origin {
    draft: Option<Uuid>,
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/organizations/{id}/packages",
            get(list_packages)
                .post(publish_package)
                .layer(DefaultBodyLimit::max(MAX_ARCHIVE_BYTES)),
        )
        .route(
            "/api/v1/packages/{id}",
            get(download_package).delete(delete_package),
        )
}

pub(crate) async fn tell(state: &AppState, organization: Uuid) {
    let message = ServerMessage::PackagesChanged { organization };
    state
        .hub
        .tell_since(organization, PACKAGE_PROTOCOL, &message)
        .await;
}

/// The package, if the user can do this with the packages of its organization.
pub(crate) async fn package_for(
    state: &AppState,
    id: Uuid,
    user: Uuid,
    action: Action,
) -> Result<TeamPackage, HttpError> {
    let package = found(&state.database, id).await?;
    authorize(state, package.organization_id, user, action).await?;
    Ok(package)
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/packages",
    tag = "packages",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "All versions of the Typst packages of the organization, also the archived ones, in the sequence of their names. The newest version of a package comes first.", body = [TeamPackage]),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn list_packages(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<TeamPackage>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::UsePackages).await?;
    Ok(Json(list(&state.database, id).await.map_err(internal)?))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/packages",
    tag = "packages",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("draft" = Option<Uuid>, Query, description = "The ID of the draft that becomes this version.")
    ),
    request_body(
        description = "The archive of the package, a tar file with gzip compression. Its file typst.toml gives the name and the version. The limit is 64 MiB.",
        content(("application/gzip"))
    ),
    responses(
        (status = 201, description = "The package. If the server has the same files with this version, it gives the package that it has.", body = TeamPackage),
        (status = 400, description = "The archive is not a correct Typst package.", body = ApiError),
        (status = 403, description = "Only an administrator can publish a package.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError),
        (status = 409, description = "The organization has or had this version with different files.", body = ApiError),
        (status = 413, description = "The archive is larger than 64 MiB.")
    )
)]
pub(crate) async fn publish_package(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Query(origin): Query<Origin>,
    archive: Bytes,
) -> Result<(StatusCode, Json<TeamPackage>), HttpError> {
    authorize(&state, id, signed.user_id, Action::ManagePackages).await?;
    let package = publish(&state.database, &state.library, id, signed.user_id, archive).await?;
    tracing::info!(user = %signed.user_id, package = %package.id, "Package published");
    if let Some(draft) = origin.draft {
        let (name, version) = (&package.name, &package.version);
        let is_draft = drafts::published(&state.database, id, draft, name, version)
            .await
            .map_err(internal)?;
        if is_draft {
            tell_projects(&state, id).await;
        }
    }
    tell(&state, id).await;
    Ok((StatusCode::CREATED, Json(package)))
}

#[utoipa::path(
    get,
    path = "/api/v1/packages/{id}",
    tag = "packages",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the version of the package.")),
    responses(
        (status = 200, description = "The archive of the package.", content_type = "application/gzip"),
        (status = 404, description = "The package does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn download_package(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, HttpError> {
    package_for(&state, id, signed.user_id, Action::UsePackages).await?;
    let content = content(&state.library, id).await.map_err(internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/gzip"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CONTENT_DISPOSITION, "attachment"),
        ],
        content,
    ))
}

#[utoipa::path(
    delete,
    path = "/api/v1/packages/{id}",
    tag = "packages",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the version of the package.")),
    responses(
        (status = 204, description = "The version is deleted. An administrator can restore it for one year. A different package cannot get its number."),
        (status = 403, description = "Only an administrator can delete a package.", body = ApiError),
        (status = 404, description = "The package does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn delete_package(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    let package = package_for(&state, id, signed.user_id, Action::ManagePackages).await?;
    let organization = package.organization_id;
    let mut transaction = state.database.begin().await.map_err(internal)?;
    let change = ItemStateChange {
        state: ItemState::Deleted,
        versions: vec![package.version.clone()],
    };
    let user = signed.user_id;
    change_package(&mut transaction, organization, &package.name, &change, user)
        .await
        .map_err(internal)?;
    let action = AuditAction::PackageDeleted;
    let (name, version) = (&package.name, &package.version);
    audit::record(
        &mut *transaction,
        organization,
        Some(user),
        action,
        name,
        version,
    )
    .await
    .map_err(internal)?;
    transaction.commit().await.map_err(internal)?;
    tracing::info!(user = %signed.user_id, package = %id, "Package deleted");
    tell(&state, organization).await;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) fn internal(error: impl std::fmt::Display) -> HttpError {
    HttpError::Internal(error.to_string())
}

fn blob_path(package: Uuid) -> BlobPath {
    BlobPath::from(format!("package/{package}"))
}

pub(crate) async fn content(
    library: &Library,
    package: Uuid,
) -> Result<Bytes, object_store::Error> {
    library
        .blobs()
        .get(&blob_path(package))
        .await?
        .bytes()
        .await
}

pub(crate) async fn list(
    pool: &PgPool,
    organization: Uuid,
) -> Result<Vec<TeamPackage>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM packages LEFT JOIN users ON users.id = packages.published_by \
         WHERE packages.organization_id = $1 AND packages.state <> 'deleted' \
         ORDER BY packages.name, string_to_array(packages.version, '.')::bigint[] DESC"
    )))
    .bind(organization)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(TeamPackage::from).collect())
}

async fn find(pool: &PgPool, id: Uuid) -> Result<Option<TeamPackage>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM packages LEFT JOIN users ON users.id = packages.published_by \
         WHERE packages.id = $1 AND packages.state <> 'deleted'"
    )))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(TeamPackage::from))
}

async fn found(pool: &PgPool, id: Uuid) -> Result<TeamPackage, HttpError> {
    find(pool, id)
        .await
        .map_err(internal)?
        .ok_or(HttpError::NotFound)
}

/// The ID and the digest of a version, also of a deleted one. The ID is empty if it is deleted.
async fn version_of(
    pool: &PgPool,
    organization: Uuid,
    manifest: &Manifest,
) -> Result<Option<(Option<Uuid>, Vec<u8>)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CASE WHEN state <> 'deleted' THEN id END, sha256 FROM packages \
         WHERE organization_id = $1 AND name = $2 AND version = $3",
    )
    .bind(organization)
    .bind(&manifest.name)
    .bind(&manifest.version)
    .fetch_optional(pool)
    .await
}

pub(crate) async fn publish(
    pool: &PgPool,
    library: &Library,
    organization: Uuid,
    user: Uuid,
    archive: Bytes,
) -> Result<TeamPackage, HttpError> {
    let reads = archive.clone();
    let (manifest, digest) = tokio::task::spawn_blocking(move || {
        presswork_package::read(reads.as_ref())
            .map(|manifest| (manifest, Sha256::digest(&reads).to_vec()))
    })
    .await
    .map_err(internal)?
    .map_err(|error| HttpError::Invalid(format!("This is not a correct package: {error}.")))?;
    if let Some((id, known)) = version_of(pool, organization, &manifest)
        .await
        .map_err(internal)?
    {
        return match id {
            Some(id) if known == digest => found(pool, id).await,
            _ => Err(HttpError::Conflict(TAKEN.to_owned())),
        };
    }
    let id = Uuid::now_v7();
    let size = i64::try_from(archive.len()).unwrap_or(i64::MAX);
    library
        .blobs()
        .put(&blob_path(id), PutPayload::from(archive))
        .await
        .map_err(internal)?;
    if let Err(error) = insert(pool, id, organization, user, &manifest, size, &digest).await {
        delete_blob(library, id).await;
        let is_taken = error
            .as_database_error()
            .is_some_and(sqlx::error::DatabaseError::is_unique_violation);
        return Err(if is_taken {
            HttpError::Conflict(TAKEN.to_owned())
        } else {
            internal(error)
        });
    }
    found(pool, id).await
}

async fn insert(
    pool: &PgPool,
    id: Uuid,
    organization: Uuid,
    user: Uuid,
    manifest: &Manifest,
    size: i64,
    digest: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO packages (id, organization_id, name, version, description, authors, license, \
         repository, compiler, size, sha256, published_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(id)
    .bind(organization)
    .bind(&manifest.name)
    .bind(&manifest.version)
    .bind(&manifest.description)
    .bind(&manifest.authors)
    .bind(&manifest.license)
    .bind(&manifest.repository)
    .bind(&manifest.compiler)
    .bind(size)
    .bind(digest)
    .bind(user)
    .execute(pool)
    .await?;
    // A new version takes the package and its draft out of the archive.
    sqlx::query(
        "UPDATE packages SET state = 'active', state_at = now(), state_by = $3 \
         WHERE organization_id = $1 AND name = $2 AND state = 'archived'",
    )
    .bind(organization)
    .bind(&manifest.name)
    .bind(user)
    .execute(pool)
    .await?;
    sqlx::query(
        "UPDATE all_projects SET state = 'active', state_at = now(), state_by = $3 \
         WHERE organization_id = $1 AND package = $2 AND state = 'archived'",
    )
    .bind(organization)
    .bind(&manifest.name)
    .bind(user)
    .execute(pool)
    .await?;
    Ok(())
}

pub(crate) async fn delete_blob(library: &Library, package: Uuid) {
    if let Err(error) = library.blobs().delete(&blob_path(package)).await {
        tracing::warn!(%error, "A package without an entry was not deleted");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TestDatabase, test_database};
    use crate::{accounts, links};

    /// A package in a folder, as an archive.
    fn archive(version: &str, text: &str) -> Bytes {
        let folder = tempfile::tempdir().unwrap();
        let manifest = format!(
            "[package]\nname = \"letterhead\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n\
             description = \"Letters of the press.\"\nauthors = [\"Ann\", \"Bob\"]\n"
        );
        std::fs::write(folder.path().join("typst.toml"), manifest).unwrap();
        std::fs::write(folder.path().join("lib.typ"), text).unwrap();
        presswork_package::pack(folder.path()).unwrap().1.into()
    }

    async fn press(database: &TestDatabase) -> (Uuid, Uuid) {
        let press = links::create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let ann = accounts::create_user(
            &database.pool,
            "ann@example.com",
            "Ann",
            "correct horse battery",
        )
        .await
        .unwrap();
        (press.id, ann.id)
    }

    #[tokio::test]
    async fn a_published_package_is_in_the_list_with_its_facts_and_its_archive() {
        let Some(database) = test_database().await else {
            return;
        };
        let (press, ann) = press(&database).await;
        let library = Library::in_memory().unwrap();
        let sent = archive("1.0.0", "#let sheet = [Paper]");

        let package = publish(&database.pool, &library, press, ann, sent.clone())
            .await
            .unwrap();

        assert_eq!(package.name, "letterhead");
        assert_eq!(package.version, "1.0.0");
        assert_eq!(package.authors, ["Ann", "Bob"]);
        assert_eq!(package.published_by_name.as_deref(), Some("Ann"));
        assert_eq!(package.size, sent.len() as u64);
        assert_eq!(package.sha256, hex(&Sha256::digest(&sent)));
        assert_eq!(content(&library, package.id).await.unwrap(), sent);
        assert_eq!(list(&database.pool, press).await.unwrap(), [package]);
    }

    #[tokio::test]
    async fn the_newest_version_comes_first_and_other_teams_see_nothing() {
        let Some(database) = test_database().await else {
            return;
        };
        let (press, ann) = press(&database).await;
        let other = links::create_organization(&database.pool, "Binders Guild")
            .await
            .unwrap();
        let library = Library::in_memory().unwrap();
        for version in ["1.9.0", "1.10.0", "1.2.0"] {
            publish(&database.pool, &library, press, ann, archive(version, ""))
                .await
                .unwrap();
        }

        let versions: Vec<String> = list(&database.pool, press)
            .await
            .unwrap()
            .into_iter()
            .map(|package| package.version)
            .collect();

        assert_eq!(versions, ["1.10.0", "1.9.0", "1.2.0"]);
        assert_eq!(list(&database.pool, other.id).await.unwrap(), []);
    }

    #[tokio::test]
    async fn a_version_never_gets_different_files() {
        let Some(database) = test_database().await else {
            return;
        };
        let (press, ann) = press(&database).await;
        let library = Library::in_memory().unwrap();
        let publish =
            |text: &str| publish(&database.pool, &library, press, ann, archive("1.0.0", text));
        let first = publish("#let sheet = [Paper]").await.unwrap();

        assert_eq!(publish("#let sheet = [Paper]").await.unwrap(), first);
        assert!(matches!(
            publish("#let sheet = [Board]").await,
            Err(HttpError::Conflict(_))
        ));

        let mut connection = database.pool.acquire().await.unwrap();
        let change = ItemStateChange {
            state: ItemState::Deleted,
            versions: vec!["1.0.0".to_owned()],
        };
        change_package(&mut connection, press, "letterhead", &change, ann)
            .await
            .unwrap();
        assert_eq!(list(&database.pool, press).await.unwrap(), []);
        assert!(matches!(
            publish("#let sheet = [Paper]").await,
            Err(HttpError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn an_archive_that_is_no_package_is_refused_with_the_reason() {
        let Some(database) = test_database().await else {
            return;
        };
        let (press, ann) = press(&database).await;
        let library = Library::in_memory().unwrap();

        for (sent, reason) in [
            (Bytes::from_static(b"no archive"), "archive"),
            (Bytes::from_static(b""), "archive"),
        ] {
            let Err(HttpError::Invalid(message)) =
                publish(&database.pool, &library, press, ann, sent).await
            else {
                panic!("the server took a package that is not correct");
            };
            assert!(message.contains(reason), "{message}");
        }
        assert_eq!(list(&database.pool, press).await.unwrap(), []);
    }
}
