use std::time::Instant;

use axum::body::Bytes;
use axum::extract::rejection::FormRejection;
use axum::extract::{DefaultBodyLimit, Form, Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use presswork_api::live::{PROOF_LIST_PROTOCOL, PROOF_PROTOCOL, ServerMessage};
use presswork_api::{ApiError, CreatedProof, NewProof, Proof, ProofComment};
use presswork_domain::Action;
use presswork_i18n::Region;
use serde::Deserialize;
use uuid::Uuid;

use crate::http::{Caller, ClientAddress, HttpError};
use crate::notifications;
use crate::proof_page;
use crate::proofs::{self, ProofError, ReaderComment};
use crate::routes::{AppState, authorize, project_organization};

const POLICY: &str = "default-src 'none'; img-src 'self'; style-src 'self'; script-src 'self'; \
                      form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/projects/{id}/proofs",
            get(list_proofs)
                .post(create_proof)
                .layer(DefaultBodyLimit::max(proofs::MAX_TEXT_BYTES)),
        )
        .route("/api/v1/proofs/{id}", delete(close_proof))
        .route(
            "/api/v1/proofs/{id}/pages/{page}",
            put(put_proof_page).layer(DefaultBodyLimit::max(proofs::MAX_PAGE_BYTES)),
        )
        .route("/api/v1/proofs/{id}/comments", get(list_proof_comments))
        .route("/proofs/{token}", get(read_proof))
        .route("/proofs/{token}/pages/{page}", get(read_page))
        .route("/proofs/{token}/comments", post(comment))
        .route("/assets/proof.css", get(style))
        .route("/assets/proof.js", get(script))
}

fn asset(kind: &'static str, content: &'static str) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        content,
    )
}

async fn style() -> impl IntoResponse {
    asset("text/css; charset=utf-8", proof_page::STYLE)
}

async fn script() -> impl IntoResponse {
    asset("text/javascript; charset=utf-8", proof_page::SCRIPT)
}

/// Reports the members that the list of proofs or the comments of a proof changed.
async fn tell_proof(state: &AppState, proof: &Proof) -> Result<(), HttpError> {
    let project = proof.project_id;
    let organization = project_organization(state, project).await?;
    let message = ServerMessage::ProofChanged {
        project,
        proof: proof.id,
    };
    state
        .hub
        .tell_since(organization, PROOF_LIST_PROTOCOL, &message)
        .await;
    Ok(())
}

async fn may(
    state: &AppState,
    proof: Uuid,
    user: Uuid,
    action: Action,
) -> Result<Proof, HttpError> {
    let proof = proofs::find(&state.database, proof)
        .await?
        .ok_or(HttpError::NotFound)?;
    let organization = project_organization(state, proof.project_id).await?;
    authorize(state, organization, user, action).await?;
    Ok(proof)
}

#[utoipa::path(
    get,
    path = "/api/v1/projects/{id}/proofs",
    tag = "proofs",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    responses(
        (status = 200, description = "The proofs of the project, with the newest first. A closed proof without comments is not in the list.", body = [Proof]),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn list_proofs(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Proof>>, HttpError> {
    let organization = project_organization(&state, id).await?;
    authorize(&state, organization, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(proofs::list(&state.database, id).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/projects/{id}/proofs",
    tag = "proofs",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    request_body(content = NewProof, description = "The title, the days that the link stays open (1 to 365), and the text of each page for screen readers."),
    responses(
        (status = 201, description = "The new proof and the token of its link. The link is /proofs/{token} on this server. It works after the server has the image of each page. The server does not show the token again.", body = CreatedProof),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn create_proof(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewProof>,
) -> Result<(StatusCode, Json<CreatedProof>), HttpError> {
    let organization = project_organization(&state, id).await?;
    authorize(&state, organization, signed.user_id, Action::EditDocuments).await?;
    let created = proofs::create(
        &state.database,
        &state.library,
        id,
        signed.user_id,
        &request,
    )
    .await?;
    tracing::info!(user = %signed.user_id, proof = %created.proof.id, "Proof link made");
    tell_proof(&state, &created.proof).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    put,
    path = "/api/v1/proofs/{id}/pages/{page}",
    tag = "proofs",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the proof."),
        ("page" = i32, Path, description = "The number of the page, from 1.")
    ),
    request_body(
        description = "The image of the page. The limit is 16 MiB.",
        content(("image/png"))
    ),
    responses(
        (status = 204, description = "The server has the image."),
        (status = 400, description = "The file is not a PNG image.", body = ApiError),
        (status = 404, description = "The proof or the page does not exist for this user, or the link is closed.", body = ApiError),
        (status = 413, description = "The image is larger than 16 MiB.")
    )
)]
pub(crate) async fn put_proof_page(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, page)): Path<(Uuid, i32)>,
    image: Bytes,
) -> Result<StatusCode, HttpError> {
    may(&state, id, signed.user_id, Action::EditDocuments).await?;
    proofs::put_page(&state.database, &state.library, id, page, image).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/api/v1/proofs/{id}",
    tag = "proofs",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the proof.")),
    responses(
        (status = 204, description = "The link is closed, and the page images are deleted. The comments stay."),
        (status = 404, description = "The proof does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn close_proof(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    let proof = may(&state, id, signed.user_id, Action::EditDocuments).await?;
    proofs::close(&state.database, &state.library, id).await?;
    tracing::info!(user = %signed.user_id, proof = %id, "Proof link closed");
    tell_proof(&state, &proof).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/proofs/{id}/comments",
    tag = "proofs",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the proof.")),
    responses(
        (status = 200, description = "The comments, in the order of the pages. The place goes from 0 to 1 across the page and down the page. A comment on the full page has no place.", body = [ProofComment]),
        (status = 404, description = "The proof does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn list_proof_comments(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ProofComment>>, HttpError> {
    may(&state, id, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(proofs::comments(&state.database, id).await?))
}

fn html(status: StatusCode, page: String) -> Response {
    (
        status,
        [
            (header::CONTENT_SECURITY_POLICY, POLICY),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        Html(page),
    )
        .into_response()
}

fn refused(error: &ProofError) -> Response {
    let (status, title, text) = match error {
        ProofError::NotFound => (
            StatusCode::NOT_FOUND,
            "This link does not work",
            "The link is closed, or it is not complete. Ask the person who sent it for a new link.",
        ),
        ProofError::InvalidName => (
            StatusCode::BAD_REQUEST,
            "The comment has no name",
            "Go back and type a name of 1 to 80 characters.",
        ),
        ProofError::InvalidText => (
            StatusCode::BAD_REQUEST,
            "The server did not save the comment",
            "Go back and type a comment of 1 to 5000 characters.",
        ),
        ProofError::TooManyComments => (
            StatusCode::CONFLICT,
            "The server did not save the comment",
            "This proof has the maximum number of comments. Send your comment to the person who sent the link.",
        ),
        error => {
            tracing::error!(%error, "A proof page failed");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "The server has a problem",
                "Try again in some minutes.",
            )
        }
    };
    html(status, proof_page::notice(title, text))
}

async fn read_proof(
    State(state): State<AppState>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Response {
    let region = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|languages| languages.to_str().ok())
        .and_then(Region::of_header);
    match proofs::shared(&state.database, &token).await {
        Ok(proof) => html(StatusCode::OK, proof_page::proof(&proof, &token, region)),
        Err(error) => refused(&error),
    }
}

async fn read_page(
    State(state): State<AppState>,
    Path((token, page)): Path<(String, i32)>,
) -> Response {
    match proofs::page_image(&state.database, &state.library, &token, page).await {
        Ok(image) => (
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::CACHE_CONTROL, "private, max-age=3600"),
            ],
            image,
        )
            .into_response(),
        Err(error) => refused(&error),
    }
}

#[derive(Debug, Deserialize)]
struct CommentForm {
    page: i32,
    name: String,
    text: String,
    #[serde(default)]
    x: String,
    #[serde(default)]
    y: String,
}

impl From<CommentForm> for ReaderComment {
    fn from(form: CommentForm) -> Self {
        Self {
            page: form.page,
            place: form.x.parse().ok().zip(form.y.parse().ok()),
            name: form.name,
            text: form.text,
        }
    }
}

async fn tell_maker(state: &AppState, comment: Uuid) {
    match notifications::notify_proof(&state.database, comment).await {
        Ok(Some((user, notification))) => {
            let message = ServerMessage::Notified {
                notification: Box::new(notification),
            };
            state
                .hub
                .tell_user_since(user, PROOF_PROTOCOL, &message)
                .await;
        }
        Ok(None) => {}
        Err(error) => tracing::error!(%error, "The server cannot store a notification"),
    }
}

async fn tell_members(state: &AppState, proof: Uuid) {
    let told = match proofs::find(&state.database, proof).await {
        Ok(Some(proof)) => tell_proof(state, &proof).await,
        Ok(None) => Ok(()),
        Err(error) => Err(error.into()),
    };
    if let Err(error) = told {
        tracing::error!(?error, "The members did not hear of a new comment");
    }
}

async fn comment(
    State(state): State<AppState>,
    ClientAddress(address): ClientAddress,
    Path(token): Path<String>,
    form: Result<Form<CommentForm>, FormRejection>,
) -> Response {
    let Ok(Form(form)) = form else {
        return refused(&ProofError::InvalidText);
    };
    if state.comment_limits.take(address, Instant::now()).is_err() {
        return html(
            StatusCode::TOO_MANY_REQUESTS,
            proof_page::notice(
                "Too many comments",
                "The server did not save the comment. Go back and send it again in 15 minutes.",
            ),
        );
    }
    let comment = ReaderComment::from(form);
    match proofs::add_comment(&state.database, &token, &comment).await {
        Ok(new) => {
            tell_maker(&state, new.id).await;
            tell_members(&state, new.proof).await;
            Redirect::to(&format!("/proofs/{token}#page-{}", comment.page)).into_response()
        }
        Err(error) => refused(&error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comment_has_a_place_only_with_both_numbers() {
        let form = |x: &str, y: &str| {
            ReaderComment::from(CommentForm {
                page: 1,
                name: "Cleo".to_owned(),
                text: "A wide space.".to_owned(),
                x: x.to_owned(),
                y: y.to_owned(),
            })
            .place
        };

        assert_eq!(form("0.25", "0.5"), Some((0.25, 0.5)));
        assert_eq!(form("", ""), None);
        assert_eq!(form("0.25", ""), None);
        assert_eq!(form("left", "0.5"), None);
    }
}
