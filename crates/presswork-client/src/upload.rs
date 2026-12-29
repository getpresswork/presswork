//! Sends a file, and waits for the server as long as the file moves.

use std::convert::Infallible;
use std::pin::pin;
use std::time::Duration;

use futures::{Stream, StreamExt, stream};
use reqwest::header::CONTENT_LENGTH;
use reqwest::{Body, RequestBuilder};
use tokio::sync::watch;
use tokio::time::timeout;

use crate::live::ClientError;

const PART_BYTES: usize = 64 * 1024;
/// An upload stops if no part of the file moves for this time.
const STALL_TIME: Duration = Duration::from_secs(60);
/// The time for the last bytes on their way, and for the server to store the file.
const ANSWER_TIME: Duration = Duration::from_secs(300);

pub(crate) async fn upload<T>(
    request: RequestBuilder,
    content: Vec<u8>,
    answer: impl AsyncFnOnce(RequestBuilder) -> Result<T, ClientError>,
) -> Result<T, ClientError> {
    let (moved, progress) = watch::channel(());
    let request = request
        .header(CONTENT_LENGTH, content.len())
        .body(Body::wrap_stream(parts(content, moved)));
    while_it_moves(answer(request), progress).await?
}

fn parts(
    content: Vec<u8>,
    moved: watch::Sender<()>,
) -> impl Stream<Item = Result<Vec<u8>, Infallible>> {
    stream::iter((0..content.len()).step_by(PART_BYTES)).map(move |start| {
        moved.send_replace(());
        let end = content.len().min(start + PART_BYTES);
        Ok(content[start..end].to_vec())
    })
}

async fn while_it_moves<T>(
    work: impl Future<Output = T>,
    mut progress: watch::Receiver<()>,
) -> Result<T, ClientError> {
    let mut work = pin!(work);
    loop {
        tokio::select! {
            biased;
            done = &mut work => return Ok(done),
            moved = timeout(STALL_TIME, progress.changed()) => match moved {
                Ok(Ok(())) => {}
                Ok(Err(_)) => break,
                Err(_) => return Err(ClientError::TimedOut),
            },
        }
    }
    timeout(ANSWER_TIME, work)
        .await
        .map_err(|_| ClientError::TimedOut)
}

#[cfg(test)]
mod tests {
    use std::future::pending;

    use tokio::time::sleep;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_slow_upload_goes_on_while_its_parts_move() {
        let (moved, progress) = watch::channel(());
        let slow = async move {
            for _ in 0..20 {
                sleep(Duration::from_secs(45)).await;
                moved.send_replace(());
            }
            drop(moved);
            sleep(Duration::from_secs(200)).await;
            "stored"
        };

        assert_eq!(while_it_moves(slow, progress).await.unwrap(), "stored");
    }

    #[tokio::test(start_paused = true)]
    async fn an_upload_that_does_not_move_stops() {
        let (_moved, progress) = watch::channel(());

        let stopped = while_it_moves(pending::<()>(), progress).await;

        assert!(matches!(stopped, Err(ClientError::TimedOut)), "{stopped:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_never_answers_ends_the_upload() {
        let (moved, progress) = watch::channel(());
        drop(moved);

        let stopped = while_it_moves(pending::<()>(), progress).await;

        assert!(matches!(stopped, Err(ClientError::TimedOut)), "{stopped:?}");
    }

    #[tokio::test]
    async fn the_parts_are_the_whole_file_in_its_order() {
        let content: Vec<u8> = (0..=250).cycle().take(PART_BYTES * 2 + 9).collect();
        let (moved, _progress) = watch::channel(());

        let sent: Vec<Vec<u8>> = parts(content.clone(), moved)
            .map(|part| part.unwrap())
            .collect()
            .await;

        assert_eq!(sent.len(), 3);
        assert_eq!(sent.concat(), content);
    }
}
