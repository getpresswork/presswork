use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use futures::TryStreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::postgres::PgConnection;
use sqlx::{AssertSqlSafe, PgPool};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::database;
use crate::offsite::{self, Offsite};

const FORMAT: u32 = 1;
const MANIFEST: &str = "presswork-backup.json";
const TABLES: &str = "tables";
const BLOBS: &str = "blobs";
const INDEX: &str = "index";
const MIGRATIONS_TABLE: &str = "_sqlx_migrations";

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
    #[error("a file operation failed: {0}")]
    File(#[from] std::io::Error),
    #[error("the backup file has no valid manifest: {0}")]
    Manifest(String),
    #[error("the backup file has format {0}, but this server reads only format {FORMAT}")]
    Format(u32),
    #[error(
        "the backup has database version {backup}, but this server has version {server}. Restore with the server release that made the backup"
    )]
    Migration { backup: i64, server: i64 },
    #[error("the data of the table {0} in the backup file is not correct")]
    Damaged(String),
    #[error("the backup file must contain {expected} library files, but it contains {found}")]
    Files { expected: u64, found: u64 },
    #[error("the table {0} contains data. Restore only into an empty database")]
    NotEmpty(String),
    #[error("the folder {} contains files. Restore only into an empty data folder", .0.display())]
    DataNotEmpty(PathBuf),
    #[error("the foreign keys of these tables make a loop: {0}")]
    Loop(String),
    #[error("the file {} exists already", .0.display())]
    Exists(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Manifest {
    format: u32,
    server: String,
    migration: i64,
    created: String,
    tables: Vec<Table>,
    files: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Table {
    name: String,
    columns: Vec<String>,
    rows: u64,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub tables: usize,
    pub rows: u64,
    pub files: u64,
    pub migration: i64,
}

impl Manifest {
    fn summary(&self) -> Summary {
        Summary {
            tables: self.tables.len(),
            rows: self.tables.iter().map(|table| table.rows).sum(),
            files: self.files,
            migration: self.migration,
        }
    }
}

pub async fn backup(pool: &PgPool, data: &Path, output: &Path) -> Result<Summary, BackupError> {
    if output.exists() {
        return Err(BackupError::Exists(output.to_owned()));
    }
    let parent = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let staging = parent.join(format!(".presswork-backup-{}", Uuid::now_v7()));
    let result = backup_into(pool, data, output, &staging).await;
    let _ = tokio::fs::remove_dir_all(&staging).await;
    result
}

async fn backup_into(
    pool: &PgPool,
    data: &Path,
    output: &Path,
    staging: &Path,
) -> Result<Summary, BackupError> {
    tokio::fs::create_dir_all(staging.join(TABLES)).await?;
    let mut transaction = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .await?;
    let mut tables = Vec::new();
    for (name, columns) in schema(&mut transaction).await? {
        let path = table_file(staging, &name);
        let (rows, sha256) = copy_out(&mut transaction, &name, &columns, &path).await?;
        tables.push(Table {
            name,
            columns,
            rows,
            sha256,
        });
    }
    transaction.rollback().await?;
    let manifest = Manifest {
        format: FORMAT,
        server: env!("CARGO_PKG_VERSION").to_owned(),
        migration: database::latest_migration(),
        created: jiff::Timestamp::now().to_string(),
        tables,
        files: 0,
    };
    let (staging, blobs, output) = (staging.to_owned(), data.join(BLOBS), output.to_owned());
    tokio::task::spawn_blocking(move || write_archive(&staging, &blobs, &output, manifest))
        .await
        .map_err(std::io::Error::other)?
}

async fn schema(connection: &mut PgConnection) -> Result<Vec<(String, Vec<String>)>, BackupError> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT c.relname::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
         WHERE n.nspname = current_schema() AND c.relkind = 'r' AND c.relname <> $1",
    )
    .bind(MIGRATIONS_TABLE)
    .fetch_all(&mut *connection)
    .await?;
    let references: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.relname::text, p.relname::text FROM pg_constraint k \
         JOIN pg_class c ON c.oid = k.conrelid JOIN pg_class p ON p.oid = k.confrelid \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         WHERE k.contype = 'f' AND n.nspname = current_schema()",
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut schema = Vec::new();
    for table in table_order(&tables, &references)? {
        let columns: Vec<String> = sqlx::query_scalar(
            "SELECT column_name::text FROM information_schema.columns \
             WHERE table_schema = current_schema() AND table_name = $1 AND is_generated = 'NEVER' \
             ORDER BY ordinal_position",
        )
        .bind(&table)
        .fetch_all(&mut *connection)
        .await?;
        schema.push((table, columns));
    }
    Ok(schema)
}

fn table_order(
    tables: &[String],
    references: &[(String, String)],
) -> Result<Vec<String>, BackupError> {
    let mut waiting: BTreeMap<&str, BTreeSet<&str>> = tables
        .iter()
        .map(|table| (table.as_str(), BTreeSet::new()))
        .collect();
    for (child, parent) in references {
        if child != parent
            && waiting.contains_key(parent.as_str())
            && let Some(parents) = waiting.get_mut(child.as_str())
        {
            parents.insert(parent.as_str());
        }
    }
    let mut order = Vec::new();
    while !waiting.is_empty() {
        let ready: Vec<&str> = waiting
            .iter()
            .filter(|(_, parents)| parents.is_empty())
            .map(|(table, _)| *table)
            .collect();
        if ready.is_empty() {
            let names: Vec<&str> = waiting.keys().copied().collect();
            return Err(BackupError::Loop(names.join(", ")));
        }
        for table in ready {
            waiting.remove(table);
            for parents in waiting.values_mut() {
                parents.remove(table);
            }
            order.push(table.to_owned());
        }
    }
    Ok(order)
}

fn quote(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

fn copy_statement(table: &str, columns: &[String], direction: &str) -> String {
    let columns: Vec<String> = columns.iter().map(|column| quote(column)).collect();
    format!("COPY {} ({}) {direction}", quote(table), columns.join(", "))
}

fn table_file(folder: &Path, table: &str) -> PathBuf {
    folder.join(TABLES).join(format!("{table}.copy"))
}

async fn copy_out(
    connection: &mut PgConnection,
    table: &str,
    columns: &[String],
    path: &Path,
) -> Result<(u64, String), BackupError> {
    let mut file = tokio::fs::File::create(path).await?;
    let mut digest = Sha256::new();
    let mut rows = 0;
    let mut stream = connection
        .copy_out_raw(&copy_statement(table, columns, "TO STDOUT"))
        .await?;
    while let Some(chunk) = stream.try_next().await? {
        digest.update(&chunk);
        rows += chunk
            .iter()
            .fold(0, |count, byte| count + u64::from(*byte == b'\n'));
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    Ok((rows, hex(&digest.finalize())))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

fn write_archive(
    staging: &Path,
    blobs: &Path,
    output: &Path,
    mut manifest: Manifest,
) -> Result<Summary, BackupError> {
    let files = files_in(blobs)?;
    manifest.files = files.len() as u64;
    let mut partial = OsString::from(output.as_os_str());
    partial.push(".partial");
    let partial = PathBuf::from(partial);
    let mut archive = tar::Builder::new(GzEncoder::new(
        std::fs::File::create(&partial)?,
        Compression::default(),
    ));
    let json = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| BackupError::Manifest(error.to_string()))?;
    let mut header = tar::Header::new_gnu();
    header.set_size(json.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(jiff::Timestamp::now().as_second().unsigned_abs());
    archive.append_data(&mut header, MANIFEST, json.as_slice())?;
    for table in &manifest.tables {
        archive.append_path_with_name(
            table_file(staging, &table.name),
            Path::new(TABLES).join(format!("{}.copy", table.name)),
        )?;
    }
    for file in &files {
        archive.append_path_with_name(blobs.join(file), Path::new(BLOBS).join(file))?;
    }
    archive.into_inner()?.finish()?.sync_all()?;
    std::fs::rename(&partial, output)?;
    Ok(manifest.summary())
}

fn files_in(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(relative) = folders.pop() {
        let entries = match std::fs::read_dir(folder.join(&relative)) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let path = relative.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

pub async fn restore(pool: &PgPool, data: &Path, input: &Path) -> Result<Summary, BackupError> {
    let blobs = data.join(BLOBS);
    if !files_in(&blobs)?.is_empty() {
        return Err(BackupError::DataNotEmpty(blobs));
    }
    tokio::fs::create_dir_all(data).await?;
    let staging = data.join(format!(".restore-{}", Uuid::now_v7()));
    let result = restore_from(pool, data, input, &staging).await;
    let _ = tokio::fs::remove_dir_all(&staging).await;
    result
}

async fn restore_from(
    pool: &PgPool,
    data: &Path,
    input: &Path,
    staging: &Path,
) -> Result<Summary, BackupError> {
    let (archive, folder) = (input.to_owned(), staging.to_owned());
    let manifest = tokio::task::spawn_blocking(move || unpack(&archive, &folder))
        .await
        .map_err(std::io::Error::other)??;
    check(&manifest, database::latest_migration())?;
    let mut transaction = pool.begin().await?;
    for table in &manifest.tables {
        let statement = format!("SELECT EXISTS (SELECT 1 FROM {})", quote(&table.name));
        let filled: bool = sqlx::query_scalar(AssertSqlSafe(statement))
            .fetch_one(&mut *transaction)
            .await?;
        if filled {
            return Err(BackupError::NotEmpty(table.name.clone()));
        }
    }
    for table in &manifest.tables {
        let file = tokio::fs::File::open(table_file(staging, &table.name)).await?;
        let mut copy = transaction
            .copy_in_raw(&copy_statement(&table.name, &table.columns, "FROM STDIN"))
            .await?;
        copy.read_from(file).await?;
        if copy.finish().await? != table.rows {
            return Err(BackupError::Damaged(table.name.clone()));
        }
    }
    reset_identities(&mut transaction).await?;
    transaction.commit().await?;
    let restored = staging.join(BLOBS);
    if tokio::fs::try_exists(&restored).await? {
        if tokio::fs::try_exists(data.join(BLOBS)).await? {
            tokio::fs::remove_dir_all(data.join(BLOBS)).await?;
        }
        tokio::fs::rename(&restored, data.join(BLOBS)).await?;
    }
    if tokio::fs::try_exists(data.join(INDEX)).await? {
        tokio::fs::remove_dir_all(data.join(INDEX)).await?;
    }
    Ok(manifest.summary())
}

async fn reset_identities(connection: &mut PgConnection) -> Result<(), BackupError> {
    let columns: Vec<(String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text FROM information_schema.columns \
         WHERE table_schema = current_schema() AND is_identity = 'YES'",
    )
    .fetch_all(&mut *connection)
    .await?;
    for (table, column) in columns {
        let statement = format!(
            "SELECT setval(pg_get_serial_sequence($1, $2), coalesce(max({}), 0) + 1, false) FROM {}",
            quote(&column),
            quote(&table)
        );
        sqlx::query(AssertSqlSafe(statement))
            .bind(quote(&table))
            .bind(&column)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

fn unpack(input: &Path, staging: &Path) -> Result<Manifest, BackupError> {
    tar::Archive::new(GzDecoder::new(std::fs::File::open(input)?)).unpack(staging)?;
    let text = std::fs::read(staging.join(MANIFEST))
        .map_err(|error| BackupError::Manifest(error.to_string()))?;
    let manifest: Manifest =
        serde_json::from_slice(&text).map_err(|error| BackupError::Manifest(error.to_string()))?;
    if manifest.format != FORMAT {
        return Err(BackupError::Format(manifest.format));
    }
    for table in &manifest.tables {
        let safe = !table.name.is_empty()
            && table
                .name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_');
        if !safe || digest_of(&table_file(staging, &table.name)).ok() != Some(table.sha256.clone())
        {
            return Err(BackupError::Damaged(table.name.clone()));
        }
    }
    let found = files_in(&staging.join(BLOBS))?.len() as u64;
    if found != manifest.files {
        return Err(BackupError::Files {
            expected: manifest.files,
            found,
        });
    }
    Ok(manifest)
}

fn digest_of(path: &Path) -> std::io::Result<String> {
    digest_reader(&mut std::fs::File::open(path)?)
}

fn digest_reader(reader: &mut impl Read) -> std::io::Result<String> {
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            return Ok(hex(&digest.finalize()));
        }
        digest.update(&buffer[..read]);
    }
}

pub fn verify(input: &Path) -> Result<Summary, BackupError> {
    let mut archive = tar::Archive::new(GzDecoder::new(std::fs::File::open(input)?));
    let mut manifest: Option<Manifest> = None;
    let mut digests = BTreeMap::new();
    let mut files = 0;
    for entry in archive.entries()? {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().replace('\\', "/");
        if name == MANIFEST {
            let mut text = Vec::new();
            entry.read_to_end(&mut text)?;
            let parsed = serde_json::from_slice(&text)
                .map_err(|error| BackupError::Manifest(error.to_string()))?;
            manifest = Some(parsed);
        } else if let Some(table) = name
            .strip_prefix("tables/")
            .and_then(|rest| rest.strip_suffix(".copy"))
        {
            digests.insert(table.to_owned(), digest_reader(&mut entry)?);
        } else if name.starts_with("blobs/") && entry.header().entry_type().is_file() {
            files += 1;
        }
    }
    let manifest =
        manifest.ok_or_else(|| BackupError::Manifest(format!("{MANIFEST} is missing")))?;
    if manifest.format != FORMAT {
        return Err(BackupError::Format(manifest.format));
    }
    for table in &manifest.tables {
        if digests.get(&table.name) != Some(&table.sha256) {
            return Err(BackupError::Damaged(table.name.clone()));
        }
    }
    if files != manifest.files {
        return Err(BackupError::Files {
            expected: manifest.files,
            found: files,
        });
    }
    Ok(manifest.summary())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub folder: PathBuf,
    pub at: jiff::civil::Time,
    pub keep: usize,
    pub offsite: Option<Offsite>,
}

const SECONDS_PER_DAY: i64 = 86_400;
const BACKUP_PREFIX: &str = "presswork-";
const BACKUP_SUFFIX: &str = ".tar.gz";

fn next_run(now: jiff::Timestamp, at: jiff::civil::Time) -> jiff::Timestamp {
    let seconds = now.as_second();
    let offset = i64::from(at.hour()) * 3_600 + i64::from(at.minute()) * 60;
    let mut next = seconds - seconds.rem_euclid(SECONDS_PER_DAY) + offset;
    if next <= seconds {
        next += SECONDS_PER_DAY;
    }
    jiff::Timestamp::from_second(next).unwrap_or(now)
}

fn backup_name(at: jiff::Timestamp) -> String {
    format!(
        "{BACKUP_PREFIX}{}{BACKUP_SUFFIX}",
        at.strftime("%Y-%m-%dT%H%M%SZ")
    )
}

pub(crate) fn to_remove(mut names: Vec<String>, keep: usize) -> Vec<String> {
    names.retain(|name| name.starts_with(BACKUP_PREFIX) && name.ends_with(BACKUP_SUFFIX));
    names.sort();
    let extra = names.len().saturating_sub(keep.max(1));
    names.truncate(extra);
    names
}

fn prune(folder: &Path, keep: usize) -> std::io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    let removed = to_remove(names, keep);
    for name in &removed {
        std::fs::remove_file(folder.join(name))?;
    }
    Ok(removed)
}

pub(crate) fn backup_state(schedule: &Schedule) -> presswork_api::BackupState {
    let mut files: Vec<presswork_api::BackupFile> = std::fs::read_dir(&schedule.folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !(name.starts_with(BACKUP_PREFIX) && name.ends_with(BACKUP_SUFFIX)) {
                return None;
            }
            let metadata = entry.metadata().ok().filter(std::fs::Metadata::is_file)?;
            let modified_at = metadata
                .modified()
                .ok()
                .and_then(|time| jiff::Timestamp::try_from(time).ok())
                .unwrap_or(jiff::Timestamp::UNIX_EPOCH);
            Some(presswork_api::BackupFile {
                name,
                bytes: metadata.len(),
                modified_at,
            })
        })
        .collect();
    files.sort_by(|first, second| first.name.cmp(&second.name));
    presswork_api::BackupState {
        folder: schedule.folder.display().to_string(),
        time: schedule.at.strftime("%H:%M").to_string(),
        keep: u32::try_from(schedule.keep).unwrap_or(u32::MAX),
        files: u32::try_from(files.len()).unwrap_or(u32::MAX),
        last: files.pop(),
        offsite: schedule
            .offsite
            .as_ref()
            .map(|offsite| offsite.state(&schedule.folder)),
    }
}

pub async fn run_scheduled(
    pool: &PgPool,
    data: &Path,
    schedule: &Schedule,
) -> Result<Summary, BackupError> {
    tokio::fs::create_dir_all(&schedule.folder).await?;
    let path = schedule.folder.join(backup_name(jiff::Timestamp::now()));
    let made = backup(pool, data, &path).await?;
    let (file, folder, keep) = (path.clone(), schedule.folder.clone(), schedule.keep);
    tokio::task::spawn_blocking(move || {
        verify(&file)?;
        prune(&folder, keep)?;
        Ok::<_, BackupError>(())
    })
    .await
    .map_err(std::io::Error::other)??;
    copy_off_site(schedule, &path).await;
    Ok(made)
}

async fn copy_off_site(schedule: &Schedule, path: &Path) {
    let Some(offsite) = &schedule.offsite else {
        return;
    };
    let error = match offsite.send(path, schedule.keep).await {
        Ok(()) => {
            tracing::info!(bucket = %offsite.bucket, "The backup was copied off site");
            None
        }
        Err(error) => {
            tracing::error!(bucket = %offsite.bucket, %error, "The off-site copy of the backup failed");
            Some(error.to_string())
        }
    };
    if let Err(error) = offsite::record(&schedule.folder, path, error).await {
        tracing::error!(%error, "The result of the off-site copy cannot be written");
    }
}

pub fn start(pool: PgPool, data: PathBuf, schedule: Schedule) {
    tracing::info!(
        folder = %schedule.folder.display(),
        time = %schedule.at,
        keep = schedule.keep,
        "Scheduled backups are on"
    );
    if let Some(offsite) = &schedule.offsite {
        tracing::info!(bucket = %offsite.bucket, prefix = %offsite.prefix, "Off-site copies are on");
    }
    tokio::spawn(async move {
        loop {
            let now = jiff::Timestamp::now();
            let wait = next_run(now, schedule.at).as_second() - now.as_second();
            tokio::time::sleep(std::time::Duration::from_secs(wait.unsigned_abs())).await;
            match run_scheduled(&pool, &data, &schedule).await {
                Ok(summary) => tracing::info!(
                    tables = summary.tables,
                    rows = summary.rows,
                    files = summary.files,
                    "Scheduled backup written and checked"
                ),
                Err(error) => tracing::error!(%error, "The scheduled backup failed"),
            }
        }
    });
}

fn check(manifest: &Manifest, server: i64) -> Result<(), BackupError> {
    if manifest.format != FORMAT {
        return Err(BackupError::Format(manifest.format));
    }
    if manifest.migration != server {
        return Err(BackupError::Migration {
            backup: manifest.migration,
            server,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::test_database;
    use crate::{accounts, documents, links, work};

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn reference(child: &str, parent: &str) -> (String, String) {
        (child.to_owned(), parent.to_owned())
    }

    fn manifest(tables: Vec<Table>, files: u64) -> Manifest {
        Manifest {
            format: FORMAT,
            server: "0.2.0".to_owned(),
            migration: 19,
            created: "2026-11-29T10:00:00Z".to_owned(),
            tables,
            files,
        }
    }

    fn archive(path: &Path, manifest: &Manifest, entries: &[(&str, &[u8])]) {
        let mut builder = tar::Builder::new(GzEncoder::new(
            std::fs::File::create(path).unwrap(),
            Compression::default(),
        ));
        let json = serde_json::to_vec(manifest).unwrap();
        let mut all = vec![(MANIFEST, json.as_slice())];
        all.extend_from_slice(entries);
        for (name, bytes) in all {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            builder.append_data(&mut header, name, bytes).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn parent_tables_come_before_the_tables_that_refer_to_them() {
        let order = table_order(
            &names(&["tasks", "users", "projects", "organizations"]),
            &[
                reference("tasks", "projects"),
                reference("tasks", "users"),
                reference("projects", "organizations"),
            ],
        )
        .unwrap();

        assert_eq!(order, ["organizations", "users", "projects", "tasks"]);
    }

    #[test]
    fn a_reference_to_the_same_table_does_not_stop_the_order() {
        let order = table_order(
            &names(&["comments", "tickets"]),
            &[
                reference("comments", "comments"),
                reference("comments", "tickets"),
            ],
        )
        .unwrap();

        assert_eq!(order, ["tickets", "comments"]);
    }

    #[test]
    fn a_loop_of_references_is_an_error() {
        let error = table_order(
            &names(&["a", "b", "c"]),
            &[reference("a", "b"), reference("b", "a")],
        )
        .unwrap_err();

        assert!(matches!(error, BackupError::Loop(ref tables) if tables == "a, b"));
    }

    #[test]
    fn identifiers_are_quoted() {
        assert_eq!(quote("users"), "\"users\"");
        assert_eq!(quote("odd\"name"), "\"odd\"\"name\"");
        assert_eq!(
            copy_statement("users", &names(&["id", "name"]), "TO STDOUT"),
            "COPY \"users\" (\"id\", \"name\") TO STDOUT"
        );
    }

    #[test]
    fn a_backup_must_have_this_format_and_this_database_version() {
        let mut backup = manifest(Vec::new(), 0);
        assert!(check(&backup, 19).is_ok());
        assert!(matches!(
            check(&backup, 20),
            Err(BackupError::Migration {
                backup: 19,
                server: 20
            })
        ));

        backup.format = 2;
        assert!(matches!(check(&backup, 19), Err(BackupError::Format(2))));
    }

    #[test]
    fn unpack_reads_the_manifest_and_checks_the_tables_and_the_files() {
        let folder = tempfile::tempdir().unwrap();
        let rows = b"1\tAnn\n2\tBob\n";
        let table = Table {
            name: "users".to_owned(),
            columns: names(&["id", "name"]),
            rows: 2,
            sha256: hex(&Sha256::digest(rows)),
        };
        let backup = manifest(vec![table], 1);
        let path = folder.path().join("backup.tar.gz");
        archive(
            &path,
            &backup,
            &[
                ("tables/users.copy", rows),
                ("blobs/files/one.pdf", b"%PDF"),
            ],
        );

        let unpacked = unpack(&path, &folder.path().join("staging")).unwrap();

        assert_eq!(unpacked, backup);
        assert_eq!(unpacked.summary().rows, 2);
    }

    #[test]
    fn unpack_refuses_a_changed_table() {
        let folder = tempfile::tempdir().unwrap();
        let table = Table {
            name: "users".to_owned(),
            columns: names(&["id"]),
            rows: 1,
            sha256: hex(&Sha256::digest(b"1\n")),
        };
        let path = folder.path().join("backup.tar.gz");
        archive(
            &path,
            &manifest(vec![table], 0),
            &[("tables/users.copy", b"2\n")],
        );

        let error = unpack(&path, &folder.path().join("staging")).unwrap_err();

        assert!(matches!(error, BackupError::Damaged(ref table) if table == "users"));
    }

    #[test]
    fn unpack_refuses_missing_library_files() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("backup.tar.gz");
        archive(
            &path,
            &manifest(Vec::new(), 2),
            &[("blobs/one.pdf", b"%PDF")],
        );

        let error = unpack(&path, &folder.path().join("staging")).unwrap_err();

        assert!(matches!(
            error,
            BackupError::Files {
                expected: 2,
                found: 1
            }
        ));
    }

    #[test]
    fn unpack_refuses_a_table_name_that_is_a_path() {
        let folder = tempfile::tempdir().unwrap();
        let table = Table {
            name: "../users".to_owned(),
            columns: names(&["id"]),
            rows: 0,
            sha256: hex(&Sha256::digest(b"")),
        };
        let path = folder.path().join("backup.tar.gz");
        archive(&path, &manifest(vec![table], 0), &[]);

        let error = unpack(&path, &folder.path().join("staging")).unwrap_err();

        assert!(matches!(error, BackupError::Damaged(_)));
    }

    #[tokio::test]
    async fn a_backup_does_not_write_over_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("backup.tar.gz");
        std::fs::write(&path, b"old").unwrap();

        let error = backup(&crate::database::unreachable(), folder.path(), &path)
            .await
            .unwrap_err();

        assert!(matches!(error, BackupError::Exists(_)));
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
    }

    #[tokio::test]
    async fn a_restore_needs_an_empty_data_folder() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(folder.path().join("blobs/files")).unwrap();
        std::fs::write(folder.path().join("blobs/files/one.pdf"), b"%PDF").unwrap();

        let error = restore(
            &crate::database::unreachable(),
            folder.path(),
            &folder.path().join("backup.tar.gz"),
        )
        .await
        .unwrap_err();

        assert!(matches!(error, BackupError::DataNotEmpty(_)));
    }

    #[test]
    fn the_backup_state_tells_the_newest_file_and_the_count() {
        let folder = tempfile::tempdir().unwrap();
        for (name, bytes) in [
            ("presswork-2026-11-28T030000Z.tar.gz", 10),
            ("presswork-2026-11-29T030000Z.tar.gz", 25),
            ("notes.txt", 3),
        ] {
            std::fs::write(folder.path().join(name), vec![0; bytes]).unwrap();
        }
        let schedule = Schedule {
            folder: folder.path().to_owned(),
            at: jiff::civil::time(3, 0, 0, 0),
            keep: 7,
            offsite: None,
        };

        let state = backup_state(&schedule);

        assert_eq!(state.files, 2);
        assert_eq!(state.time, "03:00");
        assert_eq!(state.keep, 7);
        let last = state.last.unwrap();
        assert_eq!(last.name, "presswork-2026-11-29T030000Z.tar.gz");
        assert_eq!(last.bytes, 25);

        let missing = Schedule {
            folder: folder.path().join("missing"),
            ..schedule
        };
        assert_eq!(backup_state(&missing).files, 0);
        assert_eq!(backup_state(&missing).offsite, None);
    }

    fn refused_offsite(endpoint: &str) -> Offsite {
        Offsite {
            bucket: "press".to_owned(),
            endpoint: Some(endpoint.to_owned()),
            region: "auto".to_owned(),
            prefix: "presswork".to_owned(),
            access_key_id: crate::mail::Hidden("key-id".to_owned()),
            secret_access_key: crate::mail::Hidden("key-secret".to_owned()),
        }
    }

    #[tokio::test]
    async fn the_backup_state_tells_the_last_off_site_copy() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("presswork-2026-11-29T030000Z.tar.gz");
        std::fs::write(&file, b"backup").unwrap();
        offsite::record(folder.path(), &file, None).await.unwrap();
        let schedule = Schedule {
            folder: folder.path().to_owned(),
            at: jiff::civil::time(3, 0, 0, 0),
            keep: 7,
            offsite: Some(refused_offsite("http://127.0.0.1:9")),
        };

        let offsite = backup_state(&schedule).offsite.unwrap();

        assert_eq!(offsite.bucket, "press");
        assert_eq!(
            offsite.last.unwrap().name,
            "presswork-2026-11-29T030000Z.tar.gz"
        );
        assert_eq!(offsite.error, None);
    }

    #[test]
    fn the_next_run_is_today_or_tomorrow_at_the_time_in_utc() {
        let at = jiff::civil::time(3, 30, 0, 0);
        let early: jiff::Timestamp = "2026-11-29T01:00:00Z".parse().unwrap();
        let late: jiff::Timestamp = "2026-11-29T03:30:00Z".parse().unwrap();

        assert_eq!(next_run(early, at).to_string(), "2026-11-29T03:30:00Z");
        assert_eq!(next_run(late, at).to_string(), "2026-11-30T03:30:00Z");
    }

    #[test]
    fn a_backup_name_has_the_time_and_sorts_by_it() {
        let at: jiff::Timestamp = "2026-11-29T03:30:05Z".parse().unwrap();

        assert_eq!(backup_name(at), "presswork-2026-11-29T033005Z.tar.gz");
    }

    #[test]
    fn only_the_oldest_backups_over_the_count_go() {
        let names = names(&[
            "presswork-2026-11-29T033000Z.tar.gz",
            "notes.txt",
            "presswork-2026-11-27T033000Z.tar.gz",
            "presswork-2026-11-28T033000Z.tar.gz",
        ]);

        assert_eq!(
            to_remove(names.clone(), 2),
            ["presswork-2026-11-27T033000Z.tar.gz"]
        );
        assert_eq!(to_remove(names.clone(), 3), Vec::<String>::new());
        assert_eq!(to_remove(names, 0).len(), 2);
    }

    #[test]
    fn verify_reads_a_backup_without_unpacking_it() {
        let folder = tempfile::tempdir().unwrap();
        let rows = b"1\tAnn\n";
        let table = Table {
            name: "users".to_owned(),
            columns: names(&["id", "name"]),
            rows: 1,
            sha256: hex(&Sha256::digest(rows)),
        };
        let good = folder.path().join("good.tar.gz");
        archive(
            &good,
            &manifest(vec![table.clone()], 1),
            &[
                ("tables/users.copy", rows),
                ("blobs/files/one.pdf", b"%PDF"),
            ],
        );
        let changed = folder.path().join("changed.tar.gz");
        archive(
            &changed,
            &manifest(vec![table], 1),
            &[
                ("tables/users.copy", b"2\tBob\n"),
                ("blobs/files/one.pdf", b"%PDF"),
            ],
        );

        assert_eq!(verify(&good).unwrap().rows, 1);
        assert!(matches!(verify(&changed), Err(BackupError::Damaged(_))));
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 2);
    }

    #[tokio::test]
    async fn a_scheduled_backup_is_written_checked_and_keeps_the_last_files() {
        let Some(database) = test_database().await else {
            return;
        };
        let folder = tempfile::tempdir().unwrap();
        let backups = folder.path().join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        for day in ["01", "02", "03"] {
            std::fs::write(
                backups.join(format!("presswork-2026-01-{day}T033000Z.tar.gz")),
                b"old",
            )
            .unwrap();
        }
        links::create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let schedule = Schedule {
            folder: backups.clone(),
            at: jiff::civil::time(3, 30, 0, 0),
            keep: 2,
            offsite: None,
        };

        let summary = run_scheduled(&database.pool, &folder.path().join("data"), &schedule)
            .await
            .unwrap();

        assert!(summary.rows >= 1);
        let mut left: Vec<String> = std::fs::read_dir(&backups)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left.len(), 2);
        assert_eq!(left[0], "presswork-2026-01-03T033000Z.tar.gz");
        assert!(verify(&backups.join(&left[1])).is_ok());
    }

    #[tokio::test]
    async fn a_refused_off_site_copy_keeps_the_backup_and_tells_the_error() {
        let Some(database) = test_database().await else {
            return;
        };
        let (endpoint, _bucket) =
            crate::testing::fake_s3(crate::testing::FakeBucket::refusing()).await;
        let folder = tempfile::tempdir().unwrap();
        let schedule = Schedule {
            folder: folder.path().join("backups"),
            at: jiff::civil::time(3, 30, 0, 0),
            keep: 2,
            offsite: Some(refused_offsite(&endpoint)),
        };

        run_scheduled(&database.pool, &folder.path().join("data"), &schedule)
            .await
            .unwrap();

        let state = backup_state(&schedule);
        assert_eq!(state.files, 1);
        let offsite = state.offsite.unwrap();
        assert_eq!(offsite.last, None);
        assert!(offsite.error.unwrap().contains("403"));
    }

    #[tokio::test]
    async fn a_restore_gives_the_rows_and_the_files_of_the_backup() {
        let Some(source) = test_database().await else {
            return;
        };
        let Some(target) = test_database().await else {
            return;
        };
        let folder = tempfile::tempdir().unwrap();
        let (data, restored) = (folder.path().join("data"), folder.path().join("restored"));
        std::fs::create_dir_all(data.join("blobs/files")).unwrap();
        std::fs::write(data.join("blobs/files/one.pdf"), b"%PDF-1.7").unwrap();
        std::fs::create_dir_all(restored.join("index")).unwrap();
        let organization = links::create_organization(&source.pool, "Field Press")
            .await
            .unwrap();
        let user = accounts::create_user(
            &source.pool,
            "ann@example.com",
            "Ann",
            "correct horse battery",
        )
        .await
        .unwrap();
        let project = work::create_project(&source.pool, organization.id, "Atlas")
            .await
            .unwrap();
        let document = documents::create_document(&source.pool, project.id, user.id, "main.typ")
            .await
            .unwrap();
        for update in [b"first".as_slice(), b"tab\tand\nline\\"] {
            documents::append_update(&source.pool, document.id, user.id, update)
                .await
                .unwrap();
        }
        let file = folder.path().join("presswork.tar.gz");

        let made = backup(&source.pool, &data, &file).await.unwrap();
        let done = restore(&target.pool, &restored, &file).await.unwrap();

        assert_eq!(made, done);
        assert_eq!(made.files, 1);
        assert_eq!(made.migration, database::latest_migration());
        assert_eq!(
            std::fs::read(restored.join("blobs/files/one.pdf")).unwrap(),
            b"%PDF-1.7"
        );
        assert!(!restored.join("index").exists());
        let organizations: Vec<String> = sqlx::query_scalar("SELECT name FROM organizations")
            .fetch_all(&target.pool)
            .await
            .unwrap();
        assert_eq!(organizations, ["Field Press"]);
        assert_eq!(
            documents::updates(&target.pool, document.id).await.unwrap(),
            [b"first".to_vec(), b"tab\tand\nline\\".to_vec()]
        );
        documents::append_update(&target.pool, document.id, user.id, b"after")
            .await
            .unwrap();
        assert_eq!(
            documents::updates(&target.pool, document.id)
                .await
                .unwrap()
                .len(),
            3
        );
    }

    #[tokio::test]
    async fn a_restore_needs_an_empty_database() {
        let Some(database) = test_database().await else {
            return;
        };
        let folder = tempfile::tempdir().unwrap();
        links::create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let file = folder.path().join("presswork.tar.gz");
        backup(&database.pool, &folder.path().join("data"), &file)
            .await
            .unwrap();

        let error = restore(&database.pool, &folder.path().join("restored"), &file)
            .await
            .unwrap_err();

        assert!(matches!(error, BackupError::NotEmpty(ref table) if table == "organizations"));
    }
}
