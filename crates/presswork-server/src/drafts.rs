//! The projects in which a team writes the next version of a package of its server (D510).

use std::collections::BTreeMap;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use presswork_api::{ApiError, PackageDraft, Project, is_text_file};
use presswork_domain::Action;
use presswork_package::Draft;
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use crate::documents::parse_path;
use crate::http::{Caller, HttpError};
use crate::library::Library;
use crate::packages::{self, internal};
use crate::project_files::{self, StoredFile};
use crate::removed::tell_projects;
use crate::routes::{AppState, authorize};

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/packages/{id}/draft", post(open_draft))
}

#[utoipa::path(
    post,
    path = "/api/v1/packages/{id}/draft",
    tag = "packages",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the version of the package.")),
    responses(
        (status = 200, description = "The draft that the package has. It can come from a different version.", body = Project),
        (status = 201, description = "A new draft. It is a project with the files of this version and with the next free version number.", body = Project),
        (status = 400, description = "The files of the package cannot be a project.", body = ApiError),
        (status = 403, description = "Only an administrator can start a draft.", body = ApiError),
        (status = 404, description = "The package does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn open_draft(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<Project>), HttpError> {
    let user = signed.user_id;
    let (pool, library) = (&state.database, &state.library);
    let package = packages::package_for(&state, id, user, Action::UsePackages).await?;
    let organization = package.organization_id;
    if let Some(project) = find(pool, organization, &package.name)
        .await
        .map_err(internal)?
    {
        return Ok((StatusCode::OK, Json(project)));
    }
    authorize(&state, organization, user, Action::ManagePackages).await?;
    let archive = packages::content(library, id).await.map_err(internal)?;
    let next = next_version(pool, organization, &package.name)
        .await
        .map_err(internal)?;
    let draft = tokio::task::spawn_blocking(move || presswork_package::draft(&*archive, &next))
        .await
        .map_err(internal)?
        .map_err(|error| HttpError::Invalid(format!("The package cannot be a draft: {error}.")))?;
    let (project, is_new) = store(pool, library, organization, user, draft).await?;
    if !is_new {
        return Ok((StatusCode::OK, Json(project)));
    }
    tracing::info!(%user, package = package.name, project = %project.id, "Draft of a package made");
    tell_projects(&state, organization).await;
    Ok((StatusCode::CREATED, Json(project)))
}

/// The draft of a package, if it has one. An archived draft does not count.
pub(crate) async fn find(
    pool: impl PgExecutor<'_>,
    organization: Uuid,
    package: &str,
) -> Result<Option<Project>, sqlx::Error> {
    let row: Option<(Uuid, String, String)> = sqlx::query_as(
        "SELECT id, name, package_base FROM projects \
         WHERE organization_id = $1 AND package = $2 AND state = 'active' \
         ORDER BY created_at DESC, id DESC LIMIT 1",
    )
    .bind(organization)
    .bind(package)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(id, name, base)| Project {
        id,
        organization_id: organization,
        name,
        draft: Some(PackageDraft {
            package: package.to_owned(),
            base,
        }),
    }))
}

/// The number after the newest version, also after a deleted one, because its number stays used.
async fn next_version(
    pool: &PgPool,
    organization: Uuid,
    package: &str,
) -> Result<String, sqlx::Error> {
    let newest: Vec<i64> = sqlx::query_scalar(
        "SELECT max(string_to_array(version, '.')::bigint[]) FROM packages \
         WHERE organization_id = $1 AND name = $2",
    )
    .bind(organization)
    .bind(package)
    .fetch_one(pool)
    .await?;
    let number = |at: usize| newest.get(at).copied().unwrap_or_default();
    Ok(format!("{}.{}.{}", number(0), number(1), number(2) + 1))
}

/// The files of a new draft: the texts that persons write together, and all other files.
#[derive(Default)]
struct Files {
    texts: Vec<(String, Vec<u8>)>,
    others: Vec<StoredFile>,
}

impl Files {
    async fn put(
        &mut self,
        library: &Library,
        files: BTreeMap<String, Vec<u8>>,
    ) -> Result<(), HttpError> {
        for (path, content) in files {
            parse_path(&path).map_err(|_| {
                HttpError::Invalid(format!(
                    "A project cannot have a file with the name {path}."
                ))
            })?;
            match String::from_utf8(content) {
                Ok(text) if is_text_file(&path) => {
                    let update = presswork_sync::first_update(&text).map_err(internal)?;
                    self.texts.push((path, update));
                }
                Ok(text) => self.keep(library, path, text.into_bytes()).await?,
                Err(error) => self.keep(library, path, error.into_bytes()).await?,
            }
        }
        Ok(())
    }

    async fn keep(
        &mut self,
        library: &Library,
        path: String,
        content: Vec<u8>,
    ) -> Result<(), HttpError> {
        let file = project_files::put_blob(library, path, Bytes::from(content))
            .await
            .map_err(internal)?;
        self.others.push(file);
        Ok(())
    }

    async fn insert(
        &self,
        connection: &mut PgConnection,
        project: Uuid,
        user: Uuid,
    ) -> Result<(), sqlx::Error> {
        for (path, update) in &self.texts {
            let id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO documents (id, project_id, path, created_by) VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(project)
            .bind(path)
            .bind(user)
            .execute(&mut *connection)
            .await?;
            if !update.is_empty() {
                sqlx::query(
                    "INSERT INTO document_updates (document_id, data, author_id) \
                     VALUES ($1, $2, $3)",
                )
                .bind(id)
                .bind(update)
                .bind(user)
                .execute(&mut *connection)
                .await?;
            }
        }
        for file in &self.others {
            project_files::insert(&mut *connection, project, file, user).await?;
        }
        Ok(())
    }
}

/// Stores a complete draft or nothing. If a different person started a draft at the same time,
/// gives that one and `false`.
async fn store(
    pool: &PgPool,
    library: &Library,
    organization: Uuid,
    user: Uuid,
    draft: Draft,
) -> Result<(Project, bool), HttpError> {
    let mut files = Files::default();
    let part = PackageDraft {
        package: draft.name,
        base: draft.base,
    };
    let stored = match files.put(library, draft.files).await {
        Ok(()) => insert(pool, organization, user, part, &files).await,
        Err(error) => Err(error),
    };
    if !matches!(stored, Ok((_, true))) {
        for file in &files.others {
            project_files::delete_blob(library, file.id).await;
        }
    }
    stored
}

async fn insert(
    pool: &PgPool,
    organization: Uuid,
    user: Uuid,
    draft: PackageDraft,
    files: &Files,
) -> Result<(Project, bool), HttpError> {
    let mut transaction = pool.begin().await.map_err(internal)?;
    // Two administrators can click at the same time, but a package has only one draft.
    sqlx::query("SELECT id FROM organizations WHERE id = $1 FOR UPDATE")
        .bind(organization)
        .execute(&mut *transaction)
        .await
        .map_err(internal)?;
    if let Some(project) = find(&mut *transaction, organization, &draft.package)
        .await
        .map_err(internal)?
    {
        return Ok((project, false));
    }
    let project = Project {
        id: Uuid::now_v7(),
        organization_id: organization,
        name: draft.package.clone(),
        draft: Some(draft),
    };
    let made = project.draft.as_ref();
    sqlx::query(
        "INSERT INTO all_projects (id, organization_id, name, package, package_base) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(project.id)
    .bind(organization)
    .bind(&project.name)
    .bind(made.map(|draft| &draft.package))
    .bind(made.map(|draft| &draft.base))
    .execute(&mut *transaction)
    .await
    .map_err(internal)?;
    files
        .insert(&mut transaction, project.id, user)
        .await
        .map_err(internal)?;
    transaction.commit().await.map_err(internal)?;
    Ok((project, true))
}

/// Notes that the draft became this version. Gives `false` if it is no draft of the package.
pub(crate) async fn published(
    pool: &PgPool,
    organization: Uuid,
    draft: Uuid,
    package: &str,
    version: &str,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE projects SET package_base = $4 \
         WHERE id = $1 AND organization_id = $2 AND package = $3",
    )
    .bind(draft)
    .bind(organization)
    .bind(package)
    .bind(version)
    .execute(pool)
    .await?;
    Ok(changed.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use presswork_api::{ItemState, ItemStateChange};
    use presswork_sync::TextDocument;

    use super::*;
    use crate::removed::change_package;
    use crate::testing::{TestDatabase, test_database};
    use crate::{accounts, documents, links, work};

    struct Press {
        database: TestDatabase,
        library: Library,
        id: Uuid,
        ann: Uuid,
    }

    impl Press {
        async fn new() -> Option<Self> {
            let database = test_database().await?;
            let pool = &database.pool;
            let id = links::create_organization(pool, "Field Press")
                .await
                .unwrap()
                .id;
            let ann =
                accounts::create_user(pool, "ann@example.com", "Ann", "correct horse battery")
                    .await
                    .unwrap()
                    .id;
            Some(Self {
                database,
                library: Library::in_memory().unwrap(),
                id,
                ann,
            })
        }

        async fn publish(&self, version: &str) {
            let archive = Bytes::from(package(version));
            let (pool, library) = (&self.database.pool, &self.library);
            packages::publish(pool, library, self.id, self.ann, archive)
                .await
                .unwrap();
        }

        async fn store(&self, archive: Vec<u8>) -> Result<(Project, bool), HttpError> {
            let draft = presswork_package::draft(archive.as_slice(), "1.0.1").unwrap();
            let (pool, library) = (&self.database.pool, &self.library);
            store(pool, library, self.id, self.ann, draft).await
        }

        async fn find(&self) -> Option<Project> {
            find(&self.database.pool, self.id, "paper").await.unwrap()
        }

        async fn change(&self, state: ItemState, versions: &[&str]) {
            let mut transaction = self.database.pool.begin().await.unwrap();
            let change = ItemStateChange {
                state,
                versions: versions.iter().map(|&version| version.into()).collect(),
            };
            change_package(&mut transaction, self.id, "paper", &change, self.ann)
                .await
                .unwrap();
            transaction.commit().await.unwrap();
        }

        async fn blobs(&self) -> usize {
            use futures::StreamExt as _;
            self.library.blobs().list(None).count().await
        }
    }

    fn package(version: &str) -> Vec<u8> {
        let folder = tempfile::tempdir().unwrap();
        let manifest = format!(
            "[package]\nname = \"paper\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n"
        );
        let own: [(&str, &[u8]); 3] = [
            ("typst.toml", manifest.as_bytes()),
            ("lib.typ", b"#let sheet = [Paper]"),
            ("logo.png", b"\x89PNG"),
        ];
        for (path, content) in own {
            std::fs::write(folder.path().join(path), content).unwrap();
        }
        presswork_package::pack(folder.path()).unwrap().1
    }

    #[tokio::test]
    async fn a_draft_has_the_texts_and_all_other_files_of_the_package() {
        let Some(press) = Press::new().await else {
            return;
        };
        let pool = &press.database.pool;

        let (project, is_new) = press.store(package("1.0.0")).await.unwrap();

        assert!(is_new);
        assert_eq!(project.name, "paper");
        assert_eq!(press.find().await, Some(project.clone()));
        let listed = work::projects(pool, press.id).await.unwrap();
        assert_eq!(listed, std::slice::from_ref(&project));
        let texts = documents::documents(pool, project.id).await.unwrap();
        let paths: Vec<&str> = texts.iter().map(|text| text.path.as_str()).collect();
        assert_eq!(
            paths,
            ["example.typ", "lib.typ", "presswork.toml", "typst.toml"]
        );
        let updates = documents::updates(pool, texts[1].id).await.unwrap();
        let text = TextDocument::load_all(&updates).unwrap().text();
        assert_eq!(text, "#let sheet = [Paper]");
        let others = project_files::list(pool, project.id).await.unwrap();
        assert_eq!(others.len(), 1);
        assert_eq!((others[0].path.as_str(), others[0].size), ("logo.png", 4));
    }

    #[tokio::test]
    async fn the_next_version_comes_after_a_deleted_one() {
        let Some(press) = Press::new().await else {
            return;
        };
        for version in ["1.2.0", "1.10.3", "1.10.4"] {
            press.publish(version).await;
        }
        press.change(ItemState::Deleted, &["1.10.4"]).await;

        let next = next_version(&press.database.pool, press.id, "paper").await;

        assert_eq!(next.unwrap(), "1.10.5");
    }

    #[tokio::test]
    async fn two_persons_who_click_at_the_same_time_get_one_draft() {
        let Some(press) = Press::new().await else {
            return;
        };

        let (first, second) =
            tokio::join!(press.store(package("1.0.0")), press.store(package("1.0.0")));

        let (first, second) = (first.unwrap(), second.unwrap());
        assert_eq!(first.0, second.0);
        assert_ne!(first.1, second.1);
        assert_eq!(press.blobs().await, 1);
    }

    #[tokio::test]
    async fn a_file_that_no_project_can_have_leaves_nothing_behind() {
        let Some(press) = Press::new().await else {
            return;
        };
        let archive = package("1.0.0");
        let mut draft = presswork_package::draft(archive.as_slice(), "1.0.1").unwrap();
        draft.files.insert("what?.png".to_owned(), vec![0xff]);
        let (pool, library) = (&press.database.pool, &press.library);

        let stored = store(pool, library, press.id, press.ann, draft).await;

        assert!(matches!(stored, Err(HttpError::Invalid(words)) if words.contains("what?.png")));
        assert_eq!(press.find().await, None);
        assert_eq!(press.blobs().await, 0);
    }

    #[tokio::test]
    async fn a_published_draft_starts_again_from_its_new_version() {
        let Some(press) = Press::new().await else {
            return;
        };
        let pool = &press.database.pool;
        let (project, _) = press.store(package("1.0.0")).await.unwrap();
        let published = |package| published(pool, press.id, project.id, package, "1.1.0");

        assert!(!published("ink").await.unwrap());
        assert!(published("paper").await.unwrap());

        let draft = press.find().await.and_then(|project| project.draft);
        assert_eq!(draft.map(|draft| draft.base).as_deref(), Some("1.1.0"));
    }

    #[tokio::test]
    async fn a_draft_leaves_and_comes_back_with_the_last_version_of_its_package() {
        let Some(press) = Press::new().await else {
            return;
        };
        press.publish("1.0.0").await;
        press.publish("1.1.0").await;
        let (project, _) = press.store(package("1.1.0")).await.unwrap();

        press.change(ItemState::Deleted, &["1.0.0"]).await;
        assert_eq!(press.find().await, Some(project.clone()));
        press.change(ItemState::Archived, &[]).await;
        assert_eq!(press.find().await, None);
        press.change(ItemState::Deleted, &["1.1.0"]).await;
        assert_eq!(press.find().await, None);
        press.change(ItemState::Active, &["1.0.0"]).await;
        assert_eq!(press.find().await, None);
        press.change(ItemState::Active, &["1.1.0"]).await;

        assert_eq!(press.find().await, Some(project));
    }

    #[tokio::test]
    async fn a_new_version_takes_the_draft_out_of_the_archive() {
        let Some(press) = Press::new().await else {
            return;
        };
        press.publish("1.0.0").await;
        let (project, _) = press.store(package("1.0.0")).await.unwrap();
        press.change(ItemState::Archived, &[]).await;

        press.publish("1.1.0").await;

        assert_eq!(press.find().await, Some(project));
    }
}
