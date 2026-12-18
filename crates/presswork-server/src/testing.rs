use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{AssertSqlSafe, PgPool};

use crate::database;

const URL_VARIABLE: &str = "PRESSWORK_TEST_DATABASE_URL";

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

pub(crate) struct TestDatabase {
    pub(crate) pool: PgPool,
}

pub(crate) async fn test_database() -> Option<TestDatabase> {
    let Ok(url) = std::env::var(URL_VARIABLE) else {
        eprintln!("{URL_VARIABLE} is not set, so this database test did not run.");
        return None;
    };
    let server = PgPool::connect(&url).await.unwrap();
    let name = unique_name();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&server)
        .await
        .unwrap();
    let options: PgConnectOptions = url.parse().unwrap();
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect_with(options.database(&name))
        .await
        .unwrap();
    database::migrate(&pool).await.unwrap();
    Some(TestDatabase { pool })
}

fn unique_name() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    format!(
        "presswork_test_{}_{nanos}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}
