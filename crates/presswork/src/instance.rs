use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};

const LONGEST_LINE: u64 = 64 * 1024;
const SHOW: &str = "show";
const OPEN: &str = "open ";
const LINK: &str = "link ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Request {
    Show,
    Open(PathBuf),
    Link(String),
}

impl Request {
    fn line(&self) -> Option<String> {
        match self {
            Self::Show => Some(format!("{SHOW}\n")),
            Self::Open(path) => {
                let path = path.to_str()?;
                (!path.contains(['\n', '\r'])).then(|| format!("{OPEN}{path}\n"))
            }
            Self::Link(link) => (!link.is_empty() && !link.contains(['\n', '\r']))
                .then(|| format!("{LINK}{link}\n")),
        }
    }

    fn parse(line: &str) -> Option<Self> {
        let line = line.strip_suffix('\n')?;
        if line == SHOW {
            return Some(Self::Show);
        }
        if let Some(link) = line.strip_prefix(LINK) {
            return (!link.is_empty()).then(|| Self::Link(link.to_owned()));
        }
        let path = line.strip_prefix(OPEN)?;
        (!path.is_empty()).then(|| Self::Open(PathBuf::from(path)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Endpoint(PathBuf);

#[cfg(windows)]
pub(crate) fn endpoint() -> Option<Endpoint> {
    let user: String = std::env::var("USERNAME")
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    (!user.is_empty()).then(|| {
        Endpoint(PathBuf::from(format!(
            r"\\.\pipe\{}-{user}",
            crate::APPLICATION_ID
        )))
    })
}

#[cfg(unix)]
pub(crate) fn endpoint() -> Option<Endpoint> {
    let folders = directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")?;
    let folder = folders
        .runtime_dir()
        .unwrap_or_else(|| folders.data_local_dir());
    Some(Endpoint(folder.join("instance.sock")))
}

pub(crate) fn send(endpoint: &Endpoint, request: &Request) -> io::Result<()> {
    let line = request
        .line()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    #[cfg(windows)]
    let mut stream = open_pipe(&endpoint.0)?;
    #[cfg(unix)]
    let mut stream = std::os::unix::net::UnixStream::connect(&endpoint.0)?;
    stream.write_all(line.as_bytes())?;
    stream.flush()
}

#[cfg(windows)]
fn open_pipe(path: &std::path::Path) -> io::Result<std::fs::File> {
    const PIPE_BUSY: i32 = 231;
    let mut tries = 0;
    loop {
        match std::fs::OpenOptions::new().write(true).open(path) {
            Err(error) if error.raw_os_error() == Some(PIPE_BUSY) && tries < 100 => {
                tries += 1;
                thread::sleep(std::time::Duration::from_millis(10));
            }
            result => return result,
        }
    }
}

pub(crate) fn listen(endpoint: &Endpoint) -> io::Result<UnboundedReceiver<Request>> {
    let (sender, receiver) = unbounded();
    let (ready, started) = mpsc::channel();
    let endpoint = endpoint.clone();
    thread::Builder::new()
        .name("instance".to_owned())
        .spawn(move || {
            match tokio::runtime::Builder::new_current_thread()
                .enable_io()
                .build()
            {
                Ok(runtime) => runtime.block_on(serve(endpoint, sender, ready)),
                Err(error) => drop(ready.send(Err(error))),
            }
        })?;
    started
        .recv()
        .map_err(|_| io::Error::other("the listener stopped"))??;
    Ok(receiver)
}

type Ready = mpsc::Sender<io::Result<()>>;

#[cfg(windows)]
async fn serve(endpoint: Endpoint, sender: UnboundedSender<Request>, ready: Ready) {
    use tokio::net::windows::named_pipe::ServerOptions;

    let mut server = match ServerOptions::new()
        .first_pipe_instance(true)
        .create(&endpoint.0)
    {
        Ok(server) => server,
        Err(error) => return drop(ready.send(Err(error))),
    };
    drop(ready.send(Ok(())));
    while !sender.is_closed() {
        if let Err(error) = server.connect().await {
            tracing::warn!(%error, "A second start did not connect");
        }
        let next = match ServerOptions::new().create(&endpoint.0) {
            Ok(next) => next,
            Err(error) => {
                tracing::warn!(%error, "Presswork no longer receives other starts");
                return;
            }
        };
        drop(tokio::spawn(read(
            std::mem::replace(&mut server, next),
            sender.clone(),
        )));
    }
}

#[cfg(unix)]
async fn serve(endpoint: Endpoint, sender: UnboundedSender<Request>, ready: Ready) {
    let path = &endpoint.0;
    if std::os::unix::net::UnixStream::connect(path).is_ok() {
        return drop(ready.send(Err(io::Error::from(io::ErrorKind::AddrInUse))));
    }
    drop(std::fs::remove_file(path));
    if let Some(folder) = path.parent() {
        drop(std::fs::create_dir_all(folder));
    }
    let listener = match tokio::net::UnixListener::bind(path) {
        Ok(listener) => listener,
        Err(error) => return drop(ready.send(Err(error))),
    };
    drop(ready.send(Ok(())));
    while !sender.is_closed() {
        match listener.accept().await {
            Ok((stream, _)) => drop(tokio::spawn(read(stream, sender.clone()))),
            Err(error) => tracing::warn!(%error, "A second start did not connect"),
        }
    }
}

async fn read(stream: impl AsyncRead + Unpin, sender: UnboundedSender<Request>) {
    let mut reader = BufReader::new(stream.take(LONGEST_LINE));
    let mut line = String::new();
    if reader.read_line(&mut line).await.is_ok()
        && let Some(request) = Request::parse(&line)
    {
        drop(sender.unbounded_send(request));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use futures::StreamExt;

    use super::*;

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct TestEndpoint {
        endpoint: Endpoint,
        _folder: tempfile::TempDir,
    }

    fn test_endpoint() -> TestEndpoint {
        let folder = tempfile::tempdir().unwrap();
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = if cfg!(windows) {
            PathBuf::from(format!(
                r"\\.\pipe\presswork-test-{}-{number}",
                std::process::id()
            ))
        } else {
            folder.path().join(format!("{number}.sock"))
        };
        TestEndpoint {
            endpoint: Endpoint(path),
            _folder: folder,
        }
    }

    #[test]
    fn a_request_goes_through_one_line() {
        let open = Request::Open(PathBuf::from("books").join("novel"));
        let invite = Request::Link(
            "presswork://join?server=https%3A%2F%2Fp.example&token=pwi_abc".to_owned(),
        );
        for request in [Request::Show, open, invite] {
            let line = request.line().unwrap();
            assert!(line.ends_with('\n'));
            assert_eq!(line.matches('\n').count(), 1);
            assert_eq!(Request::parse(&line), Some(request));
        }
    }

    #[test]
    fn other_lines_are_no_request() {
        assert_eq!(Request::parse("close\n"), None);
        assert_eq!(Request::parse("open \n"), None);
        assert_eq!(Request::parse(""), None);
        assert_eq!(
            Request::Open(PathBuf::from("two\nlines")).line(),
            None,
            "a path with a line break cannot go through"
        );
        assert_eq!(Request::Link("presswork://a\nb".to_owned()).line(), None);
        assert_eq!(Request::parse("link \n"), None);
    }

    #[test]
    fn the_endpoint_belongs_to_the_application() {
        let endpoint = endpoint().unwrap();
        let text = endpoint.0.to_string_lossy().to_lowercase();
        assert!(text.contains("presswork"), "{text}");
    }

    #[test]
    fn a_second_start_sends_its_requests_to_the_first() {
        let test = test_endpoint();
        let mut requests = listen(&test.endpoint).unwrap();
        let open = Request::Open(PathBuf::from("books").join("novel"));

        send(&test.endpoint, &open).unwrap();
        send(&test.endpoint, &Request::Show).unwrap();

        let received = futures::executor::block_on(async {
            vec![requests.next().await, requests.next().await]
        });
        assert_eq!(received.len(), 2);
        assert!(received.contains(&Some(open)), "{received:?}");
        assert!(received.contains(&Some(Request::Show)), "{received:?}");
    }

    #[test]
    fn without_a_first_start_the_request_does_not_go() {
        let test = test_endpoint();

        assert!(send(&test.endpoint, &Request::Show).is_err());
    }

    #[test]
    fn only_one_start_can_listen() {
        let test = test_endpoint();
        let _first = listen(&test.endpoint).unwrap();

        assert!(listen(&test.endpoint).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_socket_file_without_a_listener_is_replaced() {
        let test = test_endpoint();
        std::fs::write(&test.endpoint.0, "").unwrap();

        let mut requests = listen(&test.endpoint).unwrap();
        send(&test.endpoint, &Request::Show).unwrap();

        assert_eq!(
            futures::executor::block_on(requests.next()),
            Some(Request::Show)
        );
    }
}
