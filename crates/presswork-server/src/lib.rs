mod access;
pub mod access_tokens;
pub mod accounts;
pub mod admin;
mod annotations;
pub mod audit;
pub mod backup;
mod book_status;
pub mod chat;
mod chat_files;
mod checklists;
mod claude;
pub mod cli;
mod config;
#[cfg(test)]
mod crowd;
mod database;
pub mod documents;
mod drafts;
mod house_styles;
mod http;
mod hub;
mod isbns;
mod jobs;
mod keyed_requests;
pub mod library;
mod limits;
pub mod links;
mod live;
pub mod mail;
mod mentions;
pub mod notifications;
pub mod offsite;
mod packages;
mod permissions;
mod project_file_routes;
mod project_files;
mod proof_page;
mod proof_routes;
mod proofs;
mod quotations;
pub mod references;
mod removed;
pub mod revisions;
#[cfg(test)]
mod role_tests;
mod roles;
mod routes;
pub mod server_admin;
pub mod sessions;
mod summaries;
pub mod task_comments;
mod task_templates;
#[cfg(test)]
mod testing;
mod text_fixes;
pub mod tickets;
pub mod two_factor;
mod wiki;
#[cfg(test)]
mod wiki_tests;
mod wiki_words;
pub mod work;

use std::net::SocketAddr;
use std::num::NonZeroUsize;
use std::sync::Arc;

use presswork_ocr::{OcrEngine, OcrMyPdf};

pub use config::{Config, ConfigError};
pub use routes::{AppState, router};

#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error("the configuration has no database URL")]
    NoDatabase,
    #[error("the server cannot connect to the database: {0}")]
    Database(#[source] sqlx::Error),
    #[error("the database migrations failed: {0}")]
    Migration(#[source] sqlx::migrate::MigrateError),
    #[error("the server cannot listen on its address: {0}")]
    Listen(#[source] std::io::Error),
    #[error("the command failed: {0}")]
    Command(#[source] cli::CommandError),
    #[error("the library cannot start: {0}")]
    Library(#[source] library::LibraryError),
    #[error("email cannot start: {0}")]
    Mail(#[source] mail::MailError),
    #[error("the connection to Claude cannot start: {0}")]
    Claude(#[source] presswork_ai::Trouble),
}

async fn prepare(config: &Config) -> Result<sqlx::PgPool, ServerError> {
    let url = config
        .database_url
        .as_deref()
        .ok_or(ServerError::NoDatabase)?;
    let pool = database::connect(url)
        .await
        .map_err(ServerError::Database)?;
    database::migrate(&pool)
        .await
        .map_err(ServerError::Migration)?;
    Ok(pool)
}

pub async fn administer(config: &Config, command: cli::Command) -> Result<String, ServerError> {
    if let cli::Command::CheckBackup { input } = &command {
        return cli::check_backup(input).await.map_err(ServerError::Command);
    }
    let pool = prepare(config).await?;
    cli::execute(&pool, &config.data, config.public_url.as_deref(), command)
        .await
        .map_err(ServerError::Command)
}

async fn ocr_engine(config: &Config) -> Option<Arc<dyn OcrEngine>> {
    let Some(program) = config.ocr_program().map(str::to_owned) else {
        tracing::info!("OCR is off");
        return None;
    };
    let jobs = std::thread::available_parallelism().map_or(1, NonZeroUsize::get) / jobs::WORKERS;
    let detected = tokio::task::spawn_blocking(move || OcrMyPdf::detect(program))
        .await
        .map_err(|error| error.to_string())
        .and_then(|result| result.map_err(|error| error.to_string()));
    let engine = match detected {
        Ok(engine) => engine.with_jobs(jobs),
        Err(error) => {
            tracing::warn!(%error, "OCR is not available. Scanned pages get no text");
            return None;
        }
    };
    let missing: Vec<String> = config
        .fallback_languages()
        .into_iter()
        .filter(|language| !engine.languages().contains(language))
        .collect();
    if !missing.is_empty() {
        tracing::warn!(?missing, "Tesseract has no data for some OCR languages");
    }
    tracing::info!(
        version = engine.version(),
        languages = ?engine.languages(),
        "OCR uses OCRmyPDF"
    );
    Some(Arc::new(engine))
}

fn mailer(config: &Config) -> Result<Option<Arc<dyn mail::Mailer>>, ServerError> {
    let Some(settings) = config.mail() else {
        tracing::info!("Email is off. Invites and reset tokens go only to the administrator");
        return Ok(None);
    };
    let mailer = mail::SmtpMailer::new(&settings).map_err(ServerError::Mail)?;
    tracing::info!(from = %settings.from, "Email goes through SMTP");
    Ok(Some(Arc::new(mailer)))
}

fn claude(config: &Config) -> Result<Option<presswork_ai::Claude>, ServerError> {
    let Some(key) = config.claude_key() else {
        return Ok(None);
    };
    let claude = presswork_ai::Claude::new(key, config.claude_models(), None)
        .map_err(ServerError::Claude)?;
    tracing::info!("The server has a key for Claude");
    Ok(Some(claude))
}

pub async fn run(config: Config) -> Result<(), ServerError> {
    let stop = stop_signal();
    let pool = prepare(&config).await?;
    let mut library = library::Library::open(&config.data).map_err(ServerError::Library)?;
    if let Some(engine) = ocr_engine(&config).await {
        library = library.with_ocr(engine, config.fallback_languages());
    }
    let rebuilt = library
        .rebuild_if_empty(&pool)
        .await
        .map_err(ServerError::Library)?;
    if rebuilt > 0 {
        tracing::info!(works = rebuilt, "The search index was made again");
    }
    let listener = tokio::net::TcpListener::bind(config.listen)
        .await
        .map_err(ServerError::Listen)?;
    tracing::info!(address = %config.listen, "Presswork server started");
    let schedule = config.backup_schedule();
    if let Some(schedule) = schedule.clone() {
        backup::start(pool.clone(), config.data.clone(), schedule);
    }
    let state = AppState::new(pool, library)
        .with_trust_forwarded(config.trust_forwarded)
        .with_backups(schedule)
        .with_mail(mailer(&config)?, config.public_url.clone())
        .with_claude(claude(&config)?);
    state.start_workers();
    axum::serve(
        listener,
        router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(stop)
    .await
    .map_err(ServerError::Listen)
}

#[cfg(unix)]
fn stop_signal() -> impl Future<Output = ()> {
    use tokio::signal::unix::{SignalKind, signal};

    let terminate = signal(SignalKind::terminate());
    async move {
        match terminate {
            Ok(mut terminate) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = terminate.recv() => {}
                }
            }
            Err(error) => {
                tracing::warn!(%error, "The server cannot receive SIGTERM. Only Ctrl+C stops it");
                let _ = tokio::signal::ctrl_c().await;
            }
        }
        tracing::info!("Presswork server stops");
    }
}

#[cfg(not(unix))]
async fn stop_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Presswork server stops");
}

#[cfg(all(test, unix))]
mod tests {
    use std::process::Command;
    use std::time::Duration;

    use super::stop_signal;

    #[tokio::test]
    async fn a_terminate_signal_stops_the_server() {
        let stop = stop_signal();

        let status = Command::new("kill")
            .args(["-TERM", &std::process::id().to_string()])
            .status()
            .unwrap();

        assert!(status.success());
        tokio::time::timeout(Duration::from_secs(5), stop)
            .await
            .unwrap();
    }
}
