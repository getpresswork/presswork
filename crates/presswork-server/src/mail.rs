use std::fmt;
use std::sync::Arc;

use futures::future::BoxFuture;
use lettre::message::Mailbox;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use presswork_api::Role;
use serde::Deserialize;

#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Hidden(pub(crate) String);

impl fmt::Debug for Hidden {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("[hidden]")
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Settings {
    pub smtp_url: String,
    pub from: Mailbox,
    pub public_url: Option<String>,
}

impl fmt::Debug for Settings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Settings")
            .field("smtp_url", &Hidden(String::new()))
            .field("from", &self.from)
            .field("public_url", &self.public_url)
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MailError {
    #[error("the SMTP address is not valid: {0}")]
    Address(String),
    #[error("the email cannot be made: {0}")]
    Message(String),
    #[error("the mail server did not accept the email: {0}")]
    Send(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

pub trait Mailer: fmt::Debug + Send + Sync {
    fn send(&self, mail: Mail) -> BoxFuture<'static, Result<(), MailError>>;
}

#[derive(Clone)]
pub struct SmtpMailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl fmt::Debug for SmtpMailer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SmtpMailer")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SmtpMailer {
    pub fn new(settings: &Settings) -> Result<Self, MailError> {
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(&settings.smtp_url)
            .map_err(|error| MailError::Address(error.to_string()))?
            .build();
        Ok(Self {
            transport,
            from: settings.from.clone(),
        })
    }
}

impl Mailer for SmtpMailer {
    fn send(&self, mail: Mail) -> BoxFuture<'static, Result<(), MailError>> {
        let transport = self.transport.clone();
        let message = message(&self.from, mail);
        Box::pin(async move {
            transport
                .send(message?)
                .await
                .map(|_| ())
                .map_err(|error| MailError::Send(error.to_string()))
        })
    }
}

fn message(from: &Mailbox, mail: Mail) -> Result<Message, MailError> {
    let to: Mailbox = mail
        .to
        .parse()
        .map_err(|error: lettre::address::AddressError| MailError::Message(error.to_string()))?;
    Message::builder()
        .from(from.clone())
        .to(to)
        .subject(mail.subject)
        .body(mail.body)
        .map_err(|error| MailError::Message(error.to_string()))
}

pub(crate) fn deliver(mailer: &Arc<dyn Mailer>, mail: Mail, kind: &'static str) {
    let sending = mailer.send(mail);
    tokio::spawn(async move {
        match sending.await {
            Ok(()) => tracing::info!(kind, "Email sent"),
            Err(error) => tracing::warn!(%error, kind, "The email was not sent"),
        }
    });
}

fn address_line(public_url: Option<&str>) -> String {
    public_url.map_or_else(String::new, |url| format!("Server address: {url}\n"))
}

pub(crate) fn invite_mail(
    to: &str,
    organization: &str,
    role: Role,
    token: &str,
    expires_at: jiff::Timestamp,
    public_url: Option<&str>,
) -> Mail {
    let role = match role {
        Role::Administrator => "an administrator",
        Role::Member => "a member",
    };
    let expires = expires_at.strftime("%Y-%m-%d %H:%M UTC");
    let address = address_line(public_url);
    Mail {
        to: to.to_owned(),
        subject: format!("Your invite to {organization} on Presswork"),
        body: format!(
            "You have an invite to join {organization} on Presswork as {role}.\n\n\
             {address}Invite token: {token}\n\n\
             1. Open Presswork. To get it, go to https://getpresswork.github.io/presswork/.\n\
             2. Select Connect to a server... in the Presswork menu.\n\
             3. Select Use an invite.\n\
             4. Type the server address, the invite token, your name, and a password with 12 or more characters. Select Join.\n\n\
             The token is valid until {expires} and for one use.\n\
             If you did not expect this invite, you can ignore this email.\n"
        ),
    }
}

pub(crate) fn reset_mail(to: &str, token: &str, public_url: Option<&str>) -> Mail {
    let address = address_line(public_url);
    Mail {
        to: to.to_owned(),
        subject: "Your Presswork password reset".to_owned(),
        body: format!(
            "Somebody asked for a new password for your Presswork account.\n\n\
             {address}Reset token: {token}\n\n\
             1. Open Presswork, and select Connect to a server... in the Presswork menu.\n\
             2. Select Use a reset token.\n\
             3. Type the server address, the reset token, and a new password with 12 or more characters. Select Set password.\n\n\
             The token is valid for 24 hours and for one use. A new password ends all your sessions.\n\
             If you did not ask for a new password, you can ignore this email. Your password does not change.\n"
        ),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Mutex;

    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use super::*;

    #[derive(Debug, Default)]
    pub(crate) struct Outbox {
        pub(crate) sent: Mutex<Vec<Mail>>,
    }

    impl Outbox {
        pub(crate) fn mails(&self) -> Vec<Mail> {
            self.sent.lock().unwrap().clone()
        }
    }

    impl Mailer for Outbox {
        fn send(&self, mail: Mail) -> BoxFuture<'static, Result<(), MailError>> {
            self.sent.lock().unwrap().push(mail);
            Box::pin(async { Ok(()) })
        }
    }

    fn settings(url: &str) -> Settings {
        Settings {
            smtp_url: url.to_owned(),
            from: "Presswork <press@example.com>".parse().unwrap(),
            public_url: None,
        }
    }

    async fn fake_smtp_server() -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (reader, mut writer) = stream.into_split();
            let mut lines = BufReader::new(reader).lines();
            let mut received = Vec::new();
            writer.write_all(b"220 fake ready\r\n").await.unwrap();
            let mut data = false;
            while let Some(line) = lines.next_line().await.unwrap() {
                received.push(line.clone());
                let answer: &[u8] = if data {
                    if line != "." {
                        continue;
                    }
                    data = false;
                    b"250 queued\r\n"
                } else if line.starts_with("EHLO") {
                    b"250 fake\r\n"
                } else if line == "DATA" {
                    data = true;
                    b"354 go on\r\n"
                } else if line == "QUIT" {
                    writer.write_all(b"221 bye\r\n").await.unwrap();
                    break;
                } else {
                    b"250 ok\r\n"
                };
                writer.write_all(answer).await.unwrap();
            }
            received
        });
        (format!("smtp://{address}"), server)
    }

    #[tokio::test]
    async fn the_smtp_mailer_sends_the_email_to_the_mail_server() {
        let (url, server) = fake_smtp_server().await;
        let mailer = SmtpMailer::new(&settings(&url)).unwrap();

        mailer
            .send(Mail {
                to: "ann@example.com".to_owned(),
                subject: "Hello".to_owned(),
                body: "Text of the email.".to_owned(),
            })
            .await
            .unwrap();
        drop(mailer);

        let received = server.await.unwrap();
        assert!(
            received.contains(&"MAIL FROM:<press@example.com>".to_owned()),
            "{received:?}"
        );
        assert!(
            received.contains(&"RCPT TO:<ann@example.com>".to_owned()),
            "{received:?}"
        );
        assert!(
            received.contains(&"Subject: Hello".to_owned()),
            "{received:?}"
        );
        assert!(
            received.contains(&"Text of the email.".to_owned()),
            "{received:?}"
        );
    }

    #[test]
    fn a_wrong_smtp_address_is_an_error() {
        assert!(matches!(
            SmtpMailer::new(&settings("ftp://mail")),
            Err(MailError::Address(_))
        ));
    }

    #[test]
    fn a_wrong_recipient_is_an_error() {
        let from: Mailbox = "press@example.com".parse().unwrap();

        let result = message(
            &from,
            Mail {
                to: "not an address".to_owned(),
                subject: String::new(),
                body: String::new(),
            },
        );

        assert!(matches!(result, Err(MailError::Message(_))));
    }

    #[test]
    fn an_invite_email_has_the_token_the_role_and_the_server_address() {
        let expires = "2026-12-09T10:30:00Z".parse().unwrap();

        let mail = invite_mail(
            "bob@example.com",
            "North Press",
            Role::Member,
            "pwi_abc",
            expires,
            Some("https://press.example.com"),
        );

        assert_eq!(mail.to, "bob@example.com");
        assert_eq!(mail.subject, "Your invite to North Press on Presswork");
        assert!(mail.body.contains("North Press on Presswork as a member."));
        assert!(
            mail.body
                .contains("Server address: https://press.example.com\n")
        );
        assert!(mail.body.contains("Invite token: pwi_abc\n"));
        assert!(mail.body.contains("valid until 2026-12-09 10:30 UTC"));
        assert!(mail.body.contains("3. Select Use an invite.\n"));
    }

    #[test]
    fn a_reset_email_has_the_token_and_no_address_without_one() {
        let mail = reset_mail("ann@example.com", "pwr_xyz", None);

        assert_eq!(mail.subject, "Your Presswork password reset");
        assert!(mail.body.contains("Reset token: pwr_xyz\n"));
        assert!(!mail.body.contains("Server address"));
        assert!(mail.body.contains("2. Select Use a reset token.\n"));
    }
}
