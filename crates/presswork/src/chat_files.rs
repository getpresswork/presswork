use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use presswork_api::live::ChatFile;
use uuid::Uuid;

use crate::chat_panel::media_type;
use crate::server_dialog::{Connection, Problem, problem};

pub(crate) const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone)]
pub(crate) struct PickedFile {
    pub(crate) name: String,
    pub(crate) content: Arc<Vec<u8>>,
}

impl fmt::Debug for PickedFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PickedFile")
            .field("name", &self.name)
            .field("bytes", &self.content.len())
            .finish()
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Picked(Option<PickedFile>),
    Shared(Result<(), Problem>),
    Target(ChatFile, Option<PathBuf>),
    Saved(String, Result<(), Failure>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    Server(Problem),
    Disk(String),
}

pub(crate) fn pick() -> Task<Option<PickedFile>> {
    Task::perform(
        async {
            let file = rfd::AsyncFileDialog::new().pick_file().await?;
            let content = file.read().await;
            Some(PickedFile {
                name: file.file_name(),
                content: Arc::new(content),
            })
        },
        |picked| picked,
    )
}

pub(crate) fn target(file: &ChatFile, title: String) -> Task<Option<PathBuf>> {
    let name = file.name.clone();
    Task::perform(
        async move {
            rfd::AsyncFileDialog::new()
                .set_title(title)
                .set_file_name(name)
                .save_file()
                .await
                .map(|file| file.path().to_path_buf())
        },
        |path| path,
    )
}

pub(crate) async fn share(
    connection: Connection,
    channel: Uuid,
    reply_to: Option<Uuid>,
    picked: PickedFile,
) -> Result<(), Problem> {
    let Connection { api, token, .. } = connection;
    let content = Arc::unwrap_or_clone(picked.content);
    api.share_chat_file(
        &token,
        channel,
        &picked.name,
        media_type(&picked.name),
        content,
        reply_to,
    )
    .await
    .map(|_| ())
    .map_err(problem)
}

pub(crate) async fn save(
    connection: Connection,
    file: ChatFile,
    path: PathBuf,
) -> Result<(), Failure> {
    let Connection { api, token, .. } = connection;
    let content = api
        .chat_file(&token, file.id)
        .await
        .map_err(|error| Failure::Server(problem(error)))?;
    tokio::task::spawn_blocking(move || std::fs::write(&path, content))
        .await
        .map_err(|error| Failure::Disk(error.to_string()))?
        .map_err(|error| Failure::Disk(error.to_string()))
}

#[cfg(test)]
mod tests {
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, serve};

    fn connection(server: &str) -> Connection {
        Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn proofs() -> ChatFile {
        ChatFile {
            id: Uuid::from_u128(60),
            name: "proofs.pdf".to_owned(),
            media_type: "application/pdf".to_owned(),
            size: 4,
        }
    }

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }

    #[test]
    fn a_saved_file_has_the_content_from_the_server() {
        let server = serve(vec![Route::new(
            "GET /api/v1/chat-files/00000000-0000-0000-0000-00000000003c",
            b"%PDF".to_vec(),
        )]);
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("proofs.pdf");

        block_on(save(connection(&server), proofs(), path.clone())).unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), b"%PDF");
        let missing = ChatFile {
            id: Uuid::from_u128(61),
            ..proofs()
        };
        assert!(matches!(
            block_on(save(connection(&server), missing, path)),
            Err(Failure::Server(_))
        ));
    }

    #[test]
    fn a_file_that_cannot_be_written_tells_why() {
        let server = serve(vec![Route::new(
            "GET /api/v1/chat-files/00000000-0000-0000-0000-00000000003c",
            b"%PDF".to_vec(),
        )]);
        let folder = tempfile::tempdir().unwrap();

        let saved = block_on(save(
            connection(&server),
            proofs(),
            folder.path().join("missing").join("proofs.pdf"),
        ));

        assert!(matches!(saved, Err(Failure::Disk(_))));
    }

    #[test]
    fn a_shared_file_goes_to_the_channel() {
        let message = serde_json::json!({
            "id": Uuid::from_u128(50),
            "organization": Uuid::from_u128(1),
            "author": Uuid::from_u128(1),
            "author_name": "Ann",
            "text": "proofs.pdf",
            "sent_at": "2026-12-04T09:00:00Z",
            "channel": Uuid::from_u128(41),
            "file": proofs(),
        });
        let server = serve(vec![Route::json(
            "POST /api/v1/channels/00000000-0000-0000-0000-000000000029/files",
            &message,
        )]);
        let picked = PickedFile {
            name: "proofs.pdf".to_owned(),
            content: Arc::new(b"%PDF".to_vec()),
        };

        let shared = block_on(share(
            connection(&server),
            Uuid::from_u128(41),
            None,
            picked.clone(),
        ));

        assert_eq!(shared, Ok(()));
        assert!(
            block_on(share(
                connection(&server),
                Uuid::from_u128(42),
                None,
                picked
            ))
            .is_err()
        );
        assert!(
            format!(
                "{:?}",
                PickedFile {
                    name: "a.pdf".to_owned(),
                    content: Arc::new(vec![0; 3]),
                }
            )
            .contains("bytes: 3")
        );
    }
}
