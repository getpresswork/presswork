use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};
use tokio::sync::OnceCell;
use uuid::Uuid;

use crate::accounts::create_user;
use crate::database;

const URL_VARIABLE: &str = "PRESSWORK_TEST_DATABASE_URL";
const NAME_START: &str = "presswork_test_";
const STOPPED_AFTER: Duration = Duration::from_hours(1);

#[derive(Debug, Default)]
pub(crate) struct FakeBucket {
    pub(crate) objects: BTreeMap<String, Vec<u8>>,
    pub(crate) authorizations: Vec<String>,
    pub(crate) refuse: bool,
    uploads: BTreeMap<String, BTreeMap<u32, Vec<u8>>>,
}

impl FakeBucket {
    pub(crate) fn refusing() -> Self {
        Self {
            refuse: true,
            ..Self::default()
        }
    }
}

pub(crate) async fn fake_s3(bucket: FakeBucket) -> (String, Arc<Mutex<FakeBucket>>) {
    let bucket = Arc::new(Mutex::new(bucket));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let router = axum::Router::new()
        .fallback(answer)
        .layer(DefaultBodyLimit::disable())
        .with_state(bucket.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (endpoint, bucket)
}

async fn answer(
    State(bucket): State<Arc<Mutex<FakeBucket>>>,
    method: Method,
    uri: Uri,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut bucket = bucket.lock().unwrap();
    if let Some(value) = headers.get(header::AUTHORIZATION) {
        let value = value.to_str().unwrap_or_default().to_owned();
        bucket.authorizations.push(value);
    }
    if bucket.refuse {
        let error = "<Error><Code>AccessDenied</Code><Message>Access Denied</Message></Error>";
        return (StatusCode::FORBIDDEN, error).into_response();
    }
    let key = uri
        .path()
        .trim_start_matches('/')
        .split_once('/')
        .map_or_else(String::new, |(_, key)| key.to_owned());
    let upload = query.get("uploadId").cloned();
    match (method, upload) {
        (Method::GET, _) if query.contains_key("list-type") => {
            let prefix = query.get("prefix").cloned().unwrap_or_default();
            let mut xml = String::from("<ListBucketResult>");
            for (key, bytes) in &bucket.objects {
                if key.starts_with(&prefix) {
                    let _ = write!(
                        xml,
                        "<Contents><Key>{key}</Key><Size>{}</Size>\
                         <LastModified>2026-12-04T03:00:00.000Z</LastModified></Contents>",
                        bytes.len()
                    );
                }
            }
            xml.push_str("</ListBucketResult>");
            xml.into_response()
        }
        (Method::POST, None) if query.contains_key("delete") => {
            let text = String::from_utf8_lossy(&body);
            let mut xml = String::from("<DeleteResult>");
            for part in text.split("<Key>").skip(1) {
                let key = part.split("</Key>").next().unwrap_or_default();
                bucket.objects.remove(key);
                let _ = write!(xml, "<Deleted><Key>{key}</Key></Deleted>");
            }
            xml.push_str("</DeleteResult>");
            xml.into_response()
        }
        (Method::POST, None) if query.contains_key("uploads") => {
            let id = format!("upload-{}", bucket.uploads.len());
            bucket.uploads.insert(id.clone(), BTreeMap::new());
            format!(
                "<InitiateMultipartUploadResult><UploadId>{id}</UploadId>\
                 </InitiateMultipartUploadResult>"
            )
            .into_response()
        }
        (Method::PUT, Some(id)) => {
            let part: u32 = query
                .get("partNumber")
                .and_then(|part| part.parse().ok())
                .unwrap_or_default();
            let Some(parts) = bucket.uploads.get_mut(&id) else {
                return StatusCode::NOT_FOUND.into_response();
            };
            parts.insert(part, body.to_vec());
            [(header::ETAG, format!("\"{id}-{part}\""))].into_response()
        }
        (Method::PUT, None) => {
            bucket.objects.insert(key, body.to_vec());
            [(header::ETAG, "\"object\"")].into_response()
        }
        (Method::POST, Some(id)) => {
            let Some(parts) = bucket.uploads.remove(&id) else {
                return StatusCode::NOT_FOUND.into_response();
            };
            bucket
                .objects
                .insert(key, parts.into_values().flatten().collect());
            "<CompleteMultipartUploadResult><ETag>\"done\"</ETag></CompleteMultipartUploadResult>"
                .into_response()
        }
        (Method::DELETE, Some(id)) => {
            bucket.uploads.remove(&id);
            StatusCode::NO_CONTENT.into_response()
        }
        (Method::DELETE, None) => {
            bucket.objects.remove(&key);
            StatusCode::NO_CONTENT.into_response()
        }
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}

/// Serves the routes on a free port, and gives the address.
/// Makes a person who is a member of the organization with the standard role.
pub(crate) async fn member(pool: &PgPool, organization: Uuid, email: &str, name: &str) -> Uuid {
    let user = create_user(pool, email, name, "correct horse battery")
        .await
        .unwrap()
        .id;
    sqlx::query(
        "INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, 'member')",
    )
    .bind(organization)
    .bind(user)
    .execute(pool)
    .await
    .unwrap();
    user
}

pub(crate) async fn serve(router: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await });
    format!("http://{address}")
}

/// A database for one test. It goes away with this value, also when the test fails.
pub(crate) struct TestDatabase {
    pub(crate) pool: PgPool,
    url: String,
    name: String,
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        let (url, name) = (self.url.clone(), self.name.clone());
        // The runtime of the test cannot wait here, so a different thread does the work.
        let work = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            runtime.block_on(async {
                let mut server = PgConnection::connect(&url).await?;
                remove(&mut server, &name, " WITH (FORCE)").await
            })
        });
        match work.join() {
            Ok(Ok(())) => {}
            Ok(Err(error)) => eprintln!("The database {} stays: {error}", self.name),
            Err(_) => eprintln!("The database {} stays.", self.name),
        }
    }
}

pub(crate) async fn test_database() -> Option<TestDatabase> {
    static CLEANED: OnceCell<()> = OnceCell::const_new();
    let Ok(url) = std::env::var(URL_VARIABLE) else {
        eprintln!("{URL_VARIABLE} is not set, so this database test did not run.");
        return None;
    };
    let mut server = PgConnection::connect(&url).await.unwrap();
    CLEANED
        .get_or_init(|| remove_databases_of_stopped_runs(&mut server))
        .await;
    let name = unique_name(now());
    create(&mut server, &name).await;
    let options: PgConnectOptions = url.parse().unwrap();
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect_lazy_with(options.database(&name));
    let database = TestDatabase { pool, url, name };
    database::migrate(&database.pool).await.unwrap();
    Some(database)
}

async fn create(server: &mut PgConnection, name: &str) {
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(server)
        .await
        .unwrap();
}

async fn remove(server: &mut PgConnection, name: &str, option: &str) -> Result<(), sqlx::Error> {
    let command = format!("DROP DATABASE IF EXISTS {name}{option}");
    sqlx::query(AssertSqlSafe(command)).execute(server).await?;
    Ok(())
}

/// A stopped process cannot remove its databases. PostgreSQL refuses to remove a
/// database that has a connection, so a long run of a different process keeps its own.
async fn remove_databases_of_stopped_runs(server: &mut PgConnection) {
    let names: Vec<String> = sqlx::query_scalar("SELECT datname::text FROM pg_database")
        .fetch_all(&mut *server)
        .await
        .unwrap();
    for name in names.iter().filter(|name| is_old(name, now())) {
        if let Err(error) = remove(server, name, "").await {
            eprintln!("The database {name} stays: {error}");
        }
    }
}

fn is_old(name: &str, now: Duration) -> bool {
    let Some(parts) = name.strip_prefix(NAME_START) else {
        return false;
    };
    let parts: Option<Vec<u64>> = parts.split('_').map(|part| part.parse().ok()).collect();
    matches!(
        parts.as_deref(),
        Some([_, nanos, _]) if now.saturating_sub(Duration::from_nanos(*nanos)) > STOPPED_AFTER
    )
}

fn now() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn unique_name(time: Duration) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!(
        "{NAME_START}{}_{}_{}",
        std::process::id(),
        time.as_nanos(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn exists(url: &str, name: &str) -> bool {
        let mut server = PgConnection::connect(url).await.unwrap();
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1)")
            .bind(name)
            .fetch_one(&mut server)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_test_database_goes_away_at_the_end_of_its_test() {
        let Some(database) = test_database().await else {
            return;
        };
        let (url, name) = (database.url.clone(), database.name.clone());
        let connection = database.pool.acquire().await.unwrap();
        assert!(exists(&url, &name).await);

        drop(database);

        assert!(!exists(&url, &name).await);
        drop(connection);
    }

    #[tokio::test]
    async fn a_failed_test_leaves_no_database() {
        let Some(database) = test_database().await else {
            return;
        };
        let (url, name) = (database.url.clone(), database.name.clone());

        let failed = tokio::spawn(async move {
            let _database = database;
            panic!("The test fails.");
        });

        assert!(failed.await.unwrap_err().is_panic());
        assert!(!exists(&url, &name).await);
    }

    #[tokio::test]
    async fn a_run_removes_the_databases_of_stopped_runs() {
        let Some(database) = test_database().await else {
            return;
        };
        let mut server = PgConnection::connect(&database.url).await.unwrap();
        let old = unique_name(now().saturating_sub(STOPPED_AFTER * 2));
        create(&mut server, &old).await;

        remove_databases_of_stopped_runs(&mut server).await;

        assert!(!exists(&database.url, &old).await);
        assert!(exists(&database.url, &database.name).await);
    }

    #[test]
    fn only_an_old_name_of_a_test_is_old() {
        let now = Duration::from_hours(10);
        let name = |hours| unique_name(Duration::from_hours(hours));

        assert!(is_old(&name(8), now));
        for name in [
            &name(10),
            &name(11),
            "presswork",
            "postgres",
            "presswork_test_1",
            "presswork_test_1_2_3_4",
            "presswork_test_1_2_books",
        ] {
            assert!(!is_old(name, now), "{name}");
        }
    }
}
