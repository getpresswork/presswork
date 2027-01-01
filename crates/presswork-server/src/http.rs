use std::convert::Infallible;
use std::future::ready;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use axum::Json;
use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::StatusCode;
use axum::http::header::{AUTHORIZATION, RETRY_AFTER};
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use presswork_api::{ApiError, IN_PROGRESS};

use crate::access_tokens::AccessTokenError;
use crate::accounts::AccountError;
use crate::admin::AdminError;
use crate::chat::ChatError;
use crate::chat_files::ChatFileError;
use crate::documents::DocumentError;
use crate::library::LibraryError;
use crate::limits;
use crate::links::LinkError;
use crate::project_files::ProjectFileError;
use crate::proofs::ProofError;
use crate::revisions::RevisionError;
use crate::routes::AppState;
use crate::server_admin::ServerAdminError;
use crate::sessions::{self, Identity, SessionError};
use crate::tickets::TicketError;
use crate::two_factor::TwoFactorError;
use crate::work::WorkError;

const BEARER: &str = "Bearer ";

#[derive(Debug)]
pub(crate) enum HttpError {
    Unauthenticated,
    WrongCredentials,
    CodeRequired,
    WrongCode,
    TooManyAttempts(Duration),
    TooManyRequests(Duration),
    MailOff,
    Invalid(String),
    Conflict(String),
    Forbidden,
    NotFound,
    LinkNotValid,
    InProgress,
    Internal(String),
}

impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::Unauthenticated => (
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Sign in to use this function.".to_owned(),
            ),
            Self::WrongCredentials => (
                StatusCode::UNAUTHORIZED,
                "wrong_credentials",
                "The email address or the password is not correct.".to_owned(),
            ),
            Self::CodeRequired => (
                StatusCode::UNAUTHORIZED,
                "code_required",
                "Type the code from your authenticator app, or a recovery code.".to_owned(),
            ),
            Self::WrongCode => (
                StatusCode::UNAUTHORIZED,
                "wrong_code",
                "The code is not correct.".to_owned(),
            ),
            Self::TooManyAttempts(wait) => {
                return too_many_attempts(wait, "Too many sign-ins failed.");
            }
            Self::TooManyRequests(wait) => return too_many_attempts(wait, "Too many requests."),
            Self::MailOff => (
                StatusCode::SERVICE_UNAVAILABLE,
                "mail_off",
                "This server cannot send email. Ask an administrator for a reset token.".to_owned(),
            ),
            Self::Invalid(message) => (StatusCode::BAD_REQUEST, "invalid_request", message),
            Self::Conflict(message) => (StatusCode::CONFLICT, "conflict", message),
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                "forbidden",
                "You do not have the permission for this function.".to_owned(),
            ),
            Self::LinkNotValid => (
                StatusCode::GONE,
                "link_not_valid",
                "The link was used, expired, or does not exist.".to_owned(),
            ),
            Self::InProgress => (
                StatusCode::CONFLICT,
                IN_PROGRESS,
                "The server still works on this request.".to_owned(),
            ),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "The item does not exist.".to_owned(),
            ),
            Self::Internal(detail) => {
                tracing::error!(%detail, "A request failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "The server cannot complete the request.".to_owned(),
                )
            }
        };
        let body = ApiError {
            code: code.to_owned(),
            message,
        };
        (status, Json(body)).into_response()
    }
}

fn too_many_attempts(wait: Duration, reason: &str) -> Response {
    let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
    let minutes = seconds.div_ceil(60).max(1);
    let unit = if minutes == 1 { "minute" } else { "minutes" };
    let body = ApiError {
        code: "too_many_attempts".to_owned(),
        message: format!("{reason} Try again in {minutes} {unit}."),
    };
    (
        StatusCode::TOO_MANY_REQUESTS,
        [(RETRY_AFTER, seconds.to_string())],
        Json(body),
    )
        .into_response()
}

impl From<AccountError> for HttpError {
    fn from(error: AccountError) -> Self {
        match error {
            AccountError::WrongCredentials => Self::WrongCredentials,
            AccountError::ShortPassword
            | AccountError::InvalidEmail
            | AccountError::InvalidName => Self::Invalid(sentence(&error.to_string())),
            AccountError::EmailTaken => Self::Conflict(sentence(&error.to_string())),
            AccountError::Hash(_) | AccountError::Database(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<SessionError> for HttpError {
    fn from(error: SessionError) -> Self {
        match error {
            SessionError::InvalidDevice => Self::Invalid(sentence(&error.to_string())),
            SessionError::Random(_) | SessionError::Database(_) => {
                Self::Internal(error.to_string())
            }
        }
    }
}

impl From<AccessTokenError> for HttpError {
    fn from(error: AccessTokenError) -> Self {
        match error {
            AccessTokenError::InvalidName | AccessTokenError::PastExpiry => {
                Self::Invalid(sentence(&error.to_string()))
            }
            AccessTokenError::TooMany => Self::Conflict(sentence(&error.to_string())),
            AccessTokenError::Random(_) | AccessTokenError::Database(_) => {
                Self::Internal(error.to_string())
            }
        }
    }
}

impl From<LinkError> for HttpError {
    fn from(error: LinkError) -> Self {
        match error {
            LinkError::NotValid => Self::LinkNotValid,
            LinkError::UnknownUser => Self::NotFound,
            LinkError::InvalidName | LinkError::UnknownRole => {
                Self::Invalid(sentence(&error.to_string()))
            }
            LinkError::Account(error) => error.into(),
            LinkError::Session(error) => error.into(),
            LinkError::Database(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<DocumentError> for HttpError {
    fn from(error: DocumentError) -> Self {
        match error {
            DocumentError::InvalidPath => Self::Invalid(sentence(&error.to_string())),
            DocumentError::PathTaken => Self::Conflict(sentence(&error.to_string())),
            DocumentError::Database(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<WorkError> for HttpError {
    fn from(error: WorkError) -> Self {
        match error {
            WorkError::InvalidName
            | WorkError::InvalidTitle
            | WorkError::LongDescription
            | WorkError::InvalidItem
            | WorkError::LongChecklist
            | WorkError::TaskCount
            | WorkError::AssigneeNotMember => Self::Invalid(sentence(&error.to_string())),
            WorkError::NotFound => Self::NotFound,
            WorkError::Database(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<RevisionError> for HttpError {
    fn from(error: RevisionError) -> Self {
        match error {
            RevisionError::InvalidMessage => Self::Invalid(sentence(&error.to_string())),
            RevisionError::NotFound | RevisionError::NotInRevision => Self::NotFound,
            RevisionError::Sync(_) | RevisionError::Database(_) => {
                Self::Internal(error.to_string())
            }
        }
    }
}

impl From<TwoFactorError> for HttpError {
    fn from(error: TwoFactorError) -> Self {
        match error {
            TwoFactorError::NotStarted | TwoFactorError::WrongCode => {
                Self::Invalid(sentence(&error.to_string()))
            }
            TwoFactorError::Random(_) | TwoFactorError::Database(_) => {
                Self::Internal(error.to_string())
            }
        }
    }
}

impl From<ChatFileError> for HttpError {
    fn from(error: ChatFileError) -> Self {
        match error {
            ChatFileError::InvalidName => Self::Invalid(sentence(&error.to_string())),
            ChatFileError::Chat(error) => error.into(),
            ChatFileError::Store(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<ProjectFileError> for HttpError {
    fn from(error: ProjectFileError) -> Self {
        match error {
            ProjectFileError::Document(error) => error.into(),
            ProjectFileError::Store(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<ProofError> for HttpError {
    fn from(error: ProofError) -> Self {
        match error {
            ProofError::InvalidTitle
            | ProofError::InvalidDays
            | ProofError::InvalidPages
            | ProofError::NotPng
            | ProofError::InvalidName
            | ProofError::InvalidText => Self::Invalid(sentence(&error.to_string())),
            ProofError::TooManyComments => Self::Conflict(sentence(&error.to_string())),
            ProofError::NotFound => Self::NotFound,
            ProofError::Token(error) => error.into(),
            ProofError::Store(_) | ProofError::Database(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<ChatError> for HttpError {
    fn from(error: ChatError) -> Self {
        match error {
            ChatError::InvalidText
            | ChatError::InvalidName
            | ChatError::InvalidMembers
            | ChatError::InvalidReply
            | ChatError::NotMembers
            | ChatError::NotPrivate => Self::Invalid(sentence(&error.to_string())),
            ChatError::NameTaken | ChatError::LastMember => {
                Self::Conflict(sentence(&error.to_string()))
            }
            ChatError::NotFound => Self::NotFound,
            ChatError::Database(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<ServerAdminError> for HttpError {
    fn from(error: ServerAdminError) -> Self {
        match error {
            ServerAdminError::NotFound | ServerAdminError::UnknownUser => Self::NotFound,
            ServerAdminError::LastServerAdmin => Self::Conflict(sentence(&error.to_string())),
            ServerAdminError::Link(error) => error.into(),
            ServerAdminError::Database(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<AdminError> for HttpError {
    fn from(error: AdminError) -> Self {
        match error {
            AdminError::NotMember => Self::NotFound,
            AdminError::LastAdministrator => Self::Conflict(sentence(&error.to_string())),
            AdminError::UnknownRole => Self::Invalid(sentence(&error.to_string())),
            AdminError::Database(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<TicketError> for HttpError {
    fn from(error: TicketError) -> Self {
        match error {
            TicketError::InvalidText
            | TicketError::InvalidAnchor
            | TicketError::AssigneeNotMember => Self::Invalid(sentence(&error.to_string())),
            TicketError::NotFound => Self::NotFound,
            TicketError::Database(_) => Self::Internal(error.to_string()),
        }
    }
}

impl From<LibraryError> for HttpError {
    fn from(error: LibraryError) -> Self {
        match error {
            LibraryError::InvalidKey(_)
            | LibraryError::InvalidTitle
            | LibraryError::InvalidCreators
            | LibraryError::InvalidTranslators
            | LibraryError::InvalidPublisher
            | LibraryError::InvalidLanguage
            | LibraryError::InvalidEntry
            | LibraryError::InvalidYear
            | LibraryError::NoFile
            | LibraryError::InvalidPageMap
            | LibraryError::NotPdf
            | LibraryError::Encrypted => Self::Invalid(sentence(&error.to_string())),
            LibraryError::KeyTaken => Self::Conflict(sentence(&error.to_string())),
            LibraryError::NotFound => Self::NotFound,
            LibraryError::Blobs(_)
            | LibraryError::Search(_)
            | LibraryError::Folder(_)
            | LibraryError::Job(_)
            | LibraryError::Ocr(_)
            | LibraryError::NoOcr
            | LibraryError::Database(_) => Self::Internal(error.to_string()),
        }
    }
}

pub(crate) struct Caller(pub(crate) Identity);

impl FromRequestParts<AppState> for Caller {
    type Rejection = HttpError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, HttpError> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix(BEARER))
            .ok_or(HttpError::Unauthenticated)?;
        sessions::identify(&state.database, token)
            .await?
            .map(Caller)
            .ok_or(HttpError::Unauthenticated)
    }
}

pub(crate) struct ClientAddress(pub(crate) Option<IpAddr>);

impl FromRequestParts<AppState> for ClientAddress {
    type Rejection = Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> impl Future<Output = Result<Self, Infallible>> + Send {
        let connection = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|info| info.0);
        ready(Ok(Self(limits::client_address(
            &parts.headers,
            connection,
            state.trust_forwarded,
        ))))
    }
}

fn sentence(text: &str) -> String {
    let mut characters = text.chars();
    let Some(first) = characters.next() else {
        return String::new();
    };
    let mut sentence: String = first.to_uppercase().chain(characters).collect();
    if !sentence.ends_with('.') {
        sentence.push('.');
    }
    sentence
}

#[cfg(test)]
mod tests {
    use http_body_util::BodyExt;

    use super::*;

    async fn expect(error: impl Into<HttpError>, status: StatusCode, code: &str) {
        let response = error.into().into_response();
        let found = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: ApiError = serde_json::from_slice(&bytes).unwrap();

        assert_eq!(
            (found, body.code.as_str()),
            (status, code),
            "{}",
            body.message
        );
        assert!(body.message.ends_with('.'), "{}", body.message);
        assert!(
            body.message.starts_with(char::is_uppercase),
            "{}",
            body.message
        );
    }

    #[tokio::test]
    async fn account_and_link_errors_have_their_status_and_code() {
        let (invalid, conflict) = (StatusCode::BAD_REQUEST, StatusCode::CONFLICT);

        expect(
            AccountError::WrongCredentials,
            StatusCode::UNAUTHORIZED,
            "wrong_credentials",
        )
        .await;
        expect(AccountError::EmailTaken, conflict, "conflict").await;
        expect(SessionError::InvalidDevice, invalid, "invalid_request").await;
        expect(AccessTokenError::PastExpiry, invalid, "invalid_request").await;
        expect(AccessTokenError::TooMany, conflict, "conflict").await;
        expect(LinkError::NotValid, StatusCode::GONE, "link_not_valid").await;
        expect(LinkError::UnknownUser, StatusCode::NOT_FOUND, "not_found").await;
        expect(LinkError::InvalidName, invalid, "invalid_request").await;
        expect(
            LinkError::Account(AccountError::ShortPassword),
            invalid,
            "invalid_request",
        )
        .await;
        expect(
            LinkError::Session(SessionError::InvalidDevice),
            invalid,
            "invalid_request",
        )
        .await;
        expect(HttpError::Forbidden, StatusCode::FORBIDDEN, "forbidden").await;
    }

    #[tokio::test]
    async fn document_work_and_library_errors_have_their_status_and_code() {
        let (invalid, conflict) = (StatusCode::BAD_REQUEST, StatusCode::CONFLICT);
        let (missing, internal) = (StatusCode::NOT_FOUND, StatusCode::INTERNAL_SERVER_ERROR);

        expect(DocumentError::InvalidPath, invalid, "invalid_request").await;
        expect(DocumentError::PathTaken, conflict, "conflict").await;
        expect(
            ProjectFileError::Document(DocumentError::PathTaken),
            conflict,
            "conflict",
        )
        .await;
        expect(WorkError::AssigneeNotMember, invalid, "invalid_request").await;
        expect(WorkError::NotFound, missing, "not_found").await;
        expect(TicketError::InvalidAnchor, invalid, "invalid_request").await;
        expect(TicketError::NotFound, missing, "not_found").await;
        expect(RevisionError::InvalidMessage, invalid, "invalid_request").await;
        expect(RevisionError::NotInRevision, missing, "not_found").await;
        expect(LibraryError::Encrypted, invalid, "invalid_request").await;
        expect(LibraryError::KeyTaken, conflict, "conflict").await;
        expect(LibraryError::NotFound, missing, "not_found").await;
        expect(LibraryError::NoOcr, internal, "internal").await;
    }

    #[test]
    fn a_sentence_starts_with_a_capital_and_ends_with_a_period() {
        assert_eq!(sentence("the name is empty"), "The name is empty.");
        assert_eq!(sentence("Done."), "Done.");
        assert_eq!(sentence(""), "");
    }
}
