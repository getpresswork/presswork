use iced::futures::channel::oneshot;

/// Does the work in its own thread, because the window does not answer to a person
/// while its thread works.
pub(crate) async fn background<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (sender, receiver) = oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            let _ = sender.send(work());
        });
    if let Err(error) = spawned {
        tracing::error!(%error, name, "The thread did not start");
    }
    receiver.await.ok()
}
