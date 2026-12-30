use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use presswork_api::live::{
    self, ClientMessage, DecodeError, EncodeError, OUTDATED_CLIENT, PING_INTERVAL, PROTOCOL,
    SILENCE_LIMIT, ServerMessage, UNSUPPORTED_PROTOCOL,
};
use rustls::ClientConfig;
use rustls_platform_verifier::BuilderVerifierExt;
use tokio::net::TcpStream;
use tokio::time::{Instant, Interval, MissedTickBehavior, interval_at, timeout};
use tokio_tungstenite::tungstenite::{self, Bytes, Message};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config,
};
use uuid::Uuid;

const UNAUTHENTICATED: &str = "unauthenticated";
const LIVE_PATH: &str = "/api/v1/live";
const CONNECT_TIME: Duration = Duration::from_secs(15);
const WELCOME_TIME: Duration = Duration::from_secs(15);

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("the server address must start with http:// or https://")]
    Address,
    #[error("the token is not valid")]
    Token,
    #[error("the connection to the server failed")]
    Connection(#[from] tungstenite::Error),
    #[error("TLS cannot start")]
    Tls(#[from] rustls::Error),
    #[error("the server did not answer in time")]
    TimedOut,
    #[error("the server refused the request: {message}")]
    Refused { code: String, message: String },
    #[error("the request to the server failed")]
    Http(#[from] reqwest::Error),
    #[error("the server answered with the status {0}")]
    Status(u16),
    #[error("the server sent an unexpected message")]
    Unexpected,
    #[error("the connection closed")]
    Closed,
    #[error("the message cannot be encoded")]
    Encode(#[from] EncodeError),
    #[error("the server sent a message that is not valid")]
    Decode(#[from] DecodeError),
}

/// The side that needs an update, because the client and the server have no protocol in common.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outdated {
    Client,
    Server,
}

impl ClientError {
    #[must_use]
    pub fn outdated(&self) -> Option<Outdated> {
        match self {
            Self::Refused { code, .. } if code == UNSUPPORTED_PROTOCOL => Some(Outdated::Server),
            Self::Refused { code, .. } if code == OUTDATED_CLIENT => Some(Outdated::Client),
            _ => None,
        }
    }

    /// Reports that the session of the token ended.
    #[must_use]
    pub fn needs_sign_in(&self) -> bool {
        matches!(self, Self::Refused { code, .. } if code == UNAUTHENTICATED)
    }
}

pub struct Live {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    user: Uuid,
    connection: u64,
    protocol: u32,
    pings: Interval,
    heard: Instant,
    silence: Duration,
}

/// The time between two pings.
fn pings(time: Duration) -> Interval {
    let mut pings = interval_at(Instant::now() + time, time);
    pings.set_missed_tick_behavior(MissedTickBehavior::Delay);
    pings
}

impl Live {
    /// Connects with the newest protocol that the server supports.
    pub async fn connect(server: &str, token: &str) -> Result<Self, ClientError> {
        let mut refusal = ClientError::Unexpected;
        for protocol in live::client_protocols() {
            match Self::connect_with(server, token, protocol).await {
                Err(error) if error.outdated() == Some(Outdated::Server) => refusal = error,
                answer => return answer,
            }
        }
        Err(refusal)
    }

    async fn connect_with(server: &str, token: &str, protocol: u32) -> Result<Self, ClientError> {
        let url = live_url(server)?;
        let connector = Connector::Rustls(Arc::new(tls()?));
        let (socket, _) = timeout(
            CONNECT_TIME,
            connect_async_tls_with_config(url, None, true, Some(connector)),
        )
        .await
        .map_err(|_| ClientError::TimedOut)??;
        let mut live = Self {
            socket,
            user: Uuid::nil(),
            connection: 0,
            protocol,
            pings: pings(PING_INTERVAL),
            heard: Instant::now(),
            silence: SILENCE_LIMIT,
        };
        live.send(&ClientMessage::Hello {
            protocol,
            token: token.to_owned(),
        })
        .await?;
        let answer = timeout(WELCOME_TIME, live.receive())
            .await
            .map_err(|_| ClientError::TimedOut)??;
        match answer {
            Some(ServerMessage::Welcome { user, connection }) => {
                live.user = user;
                live.connection = connection;
                Ok(live)
            }
            Some(ServerMessage::Error { code, message }) => {
                Err(ClientError::Refused { code, message })
            }
            Some(_) => Err(ClientError::Unexpected),
            None => Err(ClientError::Closed),
        }
    }

    #[must_use]
    pub fn user(&self) -> Uuid {
        self.user
    }

    #[must_use]
    pub fn connection(&self) -> u64 {
        self.connection
    }

    /// Reports that the server does not know the newest messages.
    #[must_use]
    pub fn has_older_server(&self) -> bool {
        self.protocol < PROTOCOL
    }

    pub async fn send(&mut self, message: &ClientMessage) -> Result<(), ClientError> {
        let bytes = live::encode(message)?;
        self.write(Message::Binary(bytes.into())).await
    }

    async fn write(&mut self, message: Message) -> Result<(), ClientError> {
        timeout(self.silence, self.socket.send(message))
            .await
            .map_err(|_| ClientError::TimedOut)??;
        Ok(())
    }

    /// Waits for the next message. A server that also does not answer a ping is lost.
    pub async fn receive(&mut self) -> Result<Option<ServerMessage>, ClientError> {
        loop {
            tokio::select! {
                message = self.socket.next() => {
                    let Some(message) = message else {
                        return Ok(None);
                    };
                    self.heard = Instant::now();
                    match message? {
                        Message::Binary(bytes) => return Ok(Some(live::decode(&bytes)?)),
                        Message::Close(_) => return Ok(None),
                        Message::Text(_)
                        | Message::Ping(_)
                        | Message::Pong(_)
                        | Message::Frame(_) => {}
                    }
                }
                _ = self.pings.tick() => {
                    if self.heard.elapsed() >= self.silence {
                        return Err(ClientError::TimedOut);
                    }
                    self.write(Message::Ping(Bytes::new())).await?;
                }
            }
        }
    }
}

impl fmt::Debug for Live {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Live")
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

pub fn live_url(server: &str) -> Result<String, ClientError> {
    let server = server_base(server)?;
    let (scheme, rest) = match server.strip_prefix("https://") {
        Some(rest) => ("wss", rest),
        None => ("ws", server.trim_start_matches("http://")),
    };
    Ok(format!("{scheme}://{rest}{LIVE_PATH}"))
}

pub(crate) fn server_base(server: &str) -> Result<&str, ClientError> {
    let server = server.trim_end_matches('/');
    let rest = server
        .strip_prefix("https://")
        .or_else(|| server.strip_prefix("http://"))
        .ok_or(ClientError::Address)?;
    if rest.is_empty() {
        return Err(ClientError::Address);
    }
    Ok(server)
}

fn tls() -> Result<ClientConfig, ClientError> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    Ok(ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_platform_verifier()?
        .with_no_client_auth())
}

#[cfg(test)]
mod tests {
    use std::future::Future;

    use futures::{SinkExt, StreamExt};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use presswork_api::live::{self, ClientMessage, PROTOCOL, ServerMessage};
    use tokio::net::{TcpListener, TcpStream};
    use tokio_tungstenite::WebSocketStream;
    use tokio_tungstenite::tungstenite::Message;
    use uuid::Uuid;

    use super::*;

    type Socket = WebSocketStream<TcpStream>;

    const ANN: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00a1);
    const DOCUMENT: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00d1);

    async fn server<F, Fut>(peer: F) -> String
    where
        F: FnOnce(Socket) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send,
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            peer(socket).await;
        });
        format!("http://{address}")
    }

    async fn read(socket: &mut Socket) -> ClientMessage {
        loop {
            if let Message::Binary(bytes) = socket.next().await.unwrap().unwrap() {
                return live::decode(&bytes).unwrap();
            }
        }
    }

    async fn write(socket: &mut Socket, message: &ServerMessage) {
        let bytes = live::encode(message).unwrap();
        socket.send(Message::Binary(bytes.into())).await.unwrap();
    }

    async fn welcome(socket: &mut Socket) {
        let hello = read(socket).await;
        assert_eq!(
            hello,
            ClientMessage::Hello {
                protocol: PROTOCOL,
                token: "pws_ann".to_owned(),
            }
        );
        write(
            socket,
            &ServerMessage::Welcome {
                user: ANN,
                connection: 12,
            },
        )
        .await;
    }

    #[test]
    fn the_live_address_comes_from_the_server_address() {
        for (server, live) in [
            (
                "https://press.example.com",
                "wss://press.example.com/api/v1/live",
            ),
            (
                "https://example.com/presswork/",
                "wss://example.com/presswork/api/v1/live",
            ),
            ("http://127.0.0.1:8080", "ws://127.0.0.1:8080/api/v1/live"),
        ] {
            assert_eq!(live_url(server).unwrap(), live);
        }
        for server in ["press.example.com", "ftp://press.example.com", ""] {
            assert!(
                matches!(live_url(server), Err(ClientError::Address)),
                "{server}"
            );
        }
    }

    #[tokio::test]
    async fn connect_says_hello_with_the_token_and_learns_the_user() {
        let address = server(|mut socket| async move { welcome(&mut socket).await }).await;

        let live = Live::connect(&address, "pws_ann").await.unwrap();

        assert_eq!(live.user(), ANN);
        assert_eq!(live.connection(), 12);
    }

    #[tokio::test]
    async fn a_refused_hello_gives_the_reason() {
        let address = server(|mut socket| async move {
            read(&mut socket).await;
            write(
                &mut socket,
                &ServerMessage::Error {
                    code: "unauthenticated".to_owned(),
                    message: "Sign in to use this function.".to_owned(),
                },
            )
            .await;
        })
        .await;

        let refused = Live::connect(&address, "pws_ann").await;

        assert!(
            refused.as_ref().is_err_and(ClientError::needs_sign_in),
            "{refused:?}"
        );
    }

    #[tokio::test]
    async fn a_server_without_an_answer_to_a_ping_is_lost() {
        let address = server(|mut socket| async move {
            welcome(&mut socket).await;
            std::future::pending::<()>().await;
        })
        .await;
        let mut live = Live::connect(&address, "pws_ann").await.unwrap();
        live.pings = pings(Duration::from_millis(20));
        live.silence = Duration::from_millis(200);

        let lost = live.receive().await;

        assert!(matches!(lost, Err(ClientError::TimedOut)), "{lost:?}");
    }

    #[tokio::test]
    async fn a_quiet_server_that_answers_pings_stays_connected() {
        let quiet = Duration::from_millis(1500);
        let address = server(move |mut socket| async move {
            welcome(&mut socket).await;
            let start = Instant::now();
            while start.elapsed() < quiet {
                socket.next().await.unwrap().unwrap();
            }
            write(
                &mut socket,
                &ServerMessage::FilesChanged { project: DOCUMENT },
            )
            .await;
            std::future::pending::<()>().await;
        })
        .await;
        let mut live = Live::connect(&address, "pws_ann").await.unwrap();
        live.pings = pings(Duration::from_millis(20));
        live.silence = quiet / 2;

        let received = live.receive().await.unwrap();

        assert_eq!(
            received,
            Some(ServerMessage::FilesChanged { project: DOCUMENT })
        );
    }

    /// A server that refuses each protocol except one, and counts the connections.
    async fn server_of(protocol: u32, code: &'static str) -> (String, Arc<AtomicU32>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let count = Arc::new(AtomicU32::new(0));
        let counter = Arc::clone(&count);
        tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                counter.fetch_add(1, Ordering::SeqCst);
                let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
                let ClientMessage::Hello { protocol: used, .. } = read(&mut socket).await else {
                    panic!("the first message is not Hello");
                };
                let answer = if used == protocol {
                    ServerMessage::Welcome {
                        user: ANN,
                        connection: 12,
                    }
                } else {
                    ServerMessage::Error {
                        code: code.to_owned(),
                        message: "The server uses a different version.".to_owned(),
                    }
                };
                write(&mut socket, &answer).await;
            }
        });
        (format!("http://{address}"), count)
    }

    #[tokio::test]
    async fn the_client_uses_the_protocol_of_an_older_server() {
        let (address, count) = server_of(PROTOCOL - 1, UNSUPPORTED_PROTOCOL).await;

        let live = Live::connect(&address, "pws_ann").await.unwrap();

        assert_eq!(live.connection(), 12);
        assert!(live.has_older_server());
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_server_of_the_same_version_gets_one_connection() {
        let (address, count) = server_of(PROTOCOL, UNSUPPORTED_PROTOCOL).await;

        let live = Live::connect(&address, "pws_ann").await.unwrap();

        assert!(!live.has_older_server());
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_server_that_is_too_old_needs_an_update() {
        let (address, _) = server_of(8, UNSUPPORTED_PROTOCOL).await;

        let error = Live::connect(&address, "pws_ann").await.unwrap_err();

        assert_eq!(error.outdated(), Some(Outdated::Server));
    }

    #[tokio::test]
    async fn a_client_that_is_too_old_tries_only_one_time() {
        let (address, count) = server_of(20, OUTDATED_CLIENT).await;

        let error = Live::connect(&address, "pws_ann").await.unwrap_err();

        assert_eq!(error.outdated(), Some(Outdated::Client));
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn messages_go_in_both_directions() {
        let address = server(|mut socket| async move {
            welcome(&mut socket).await;
            let ClientMessage::Subscribe { document, version } = read(&mut socket).await else {
                panic!("the client did not subscribe");
            };
            write(
                &mut socket,
                &ServerMessage::Subscribed {
                    document,
                    version: version.clone(),
                    data: vec![7; 3],
                },
            )
            .await;
        })
        .await;
        let mut live = Live::connect(&address, "pws_ann").await.unwrap();

        live.send(&ClientMessage::Subscribe {
            document: DOCUMENT,
            version: vec![1, 2],
        })
        .await
        .unwrap();

        assert_eq!(
            live.receive().await.unwrap(),
            Some(ServerMessage::Subscribed {
                document: DOCUMENT,
                version: vec![1, 2],
                data: vec![7; 3],
            })
        );
    }

    #[tokio::test]
    async fn receive_gives_nothing_after_the_server_closes() {
        let address = server(|mut socket| async move {
            welcome(&mut socket).await;
            socket.close(None).await.unwrap();
        })
        .await;
        let mut live = Live::connect(&address, "pws_ann").await.unwrap();

        assert_eq!(live.receive().await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_server_that_is_not_there_gives_a_connection_error() {
        let failed = Live::connect("http://127.0.0.1:1", "pws_ann").await;

        assert!(
            matches!(failed, Err(ClientError::Connection(_))),
            "{failed:?}"
        );
    }
}
