use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get, patch};
use axum::{Json, Router};
use presswork_api::live::{FILES_PROTOCOL, ServerMessage};
use presswork_api::{ApiError, Document, PathChange, ProjectFile};
use presswork_domain::Action;
use serde::Deserialize;
use uuid::Uuid;

use crate::http::{Caller, HttpError};
use crate::routes::{AppState, authorize, project_organization};
use crate::{documents, project_files};

#[derive(Debug, Deserialize)]
pub(crate) struct PathQuery {
    path: String,
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/projects/{id}/files",
            get(list_project_files)
                .put(put_project_file)
                .layer(DefaultBodyLimit::max(project_files::MAX_FILE_BYTES)),
        )
        .route(
            "/api/v1/project-files/{id}",
            get(download_project_file)
                .patch(rename_project_file)
                .delete(delete_project_file),
        )
        .route(
            "/api/v1/documents/{id}",
            patch(rename_document).delete(delete_document),
        )
}

pub(crate) async fn tell_files(state: &AppState, organization: Uuid, project: Uuid) {
    state
        .hub
        .tell_since(
            organization,
            FILES_PROTOCOL,
            &ServerMessage::FilesChanged { project },
        )
        .await;
}

async fn file(
    state: &AppState,
    id: Uuid,
    user: Uuid,
    action: Action,
) -> Result<(Uuid, ProjectFile), HttpError> {
    let file = project_files::find(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    let organization = project_organization(state, file.project_id).await?;
    authorize(state, organization, user, action).await?;
    Ok((organization, file))
}

#[utoipa::path(
    get,
    path = "/api/v1/projects/{id}/files",
    tag = "documents",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    responses(
        (status = 200, description = "The images, fonts, and other files of the project that are not documents, in the sequence of their paths.", body = [ProjectFile]),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn list_project_files(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ProjectFile>>, HttpError> {
    let organization = project_organization(&state, id).await?;
    authorize(&state, organization, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(project_files::list(&state.database, id).await?))
}

#[utoipa::path(
    put,
    path = "/api/v1/projects/{id}/files",
    tag = "documents",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the project."),
        ("path" = String, Query, description = "The path of the file in the project, with / between its parts.")
    ),
    request_body(
        description = "The content of the file. The limit is 64 MiB. A new file takes the place of the file with the same path.",
        content(("application/octet-stream"))
    ),
    responses(
        (status = 201, description = "The file. Each new content gets a new ID.", body = ProjectFile),
        (status = 400, description = "The path is not valid.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError),
        (status = 409, description = "The project has a document with this path.", body = ApiError),
        (status = 413, description = "The file is larger than 64 MiB.")
    )
)]
pub(crate) async fn put_project_file(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Query(query): Query<PathQuery>,
    content: Bytes,
) -> Result<(StatusCode, Json<ProjectFile>), HttpError> {
    let organization = project_organization(&state, id).await?;
    authorize(&state, organization, signed.user_id, Action::EditDocuments).await?;
    let file = project_files::put(
        &state.database,
        &state.library,
        id,
        signed.user_id,
        &query.path,
        content,
    )
    .await?;
    tell_files(&state, organization, id).await;
    Ok((StatusCode::CREATED, Json(file)))
}

#[utoipa::path(
    get,
    path = "/api/v1/project-files/{id}",
    tag = "documents",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the file.")),
    responses(
        (status = 200, description = "The content of the file.", content_type = "application/octet-stream"),
        (status = 404, description = "The file does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn download_project_file(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, HttpError> {
    file(&state, id, signed.user_id, Action::ReadProjects).await?;
    let content = project_files::content(&state.library, id).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CONTENT_DISPOSITION, "attachment"),
        ],
        content,
    ))
}

#[utoipa::path(
    patch,
    path = "/api/v1/project-files/{id}",
    tag = "documents",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the file.")),
    request_body = PathChange,
    responses(
        (status = 200, description = "The file with its new path.", body = ProjectFile),
        (status = 400, description = "The path is not valid.", body = ApiError),
        (status = 404, description = "The file does not exist for this user.", body = ApiError),
        (status = 409, description = "The project has a file with this path.", body = ApiError)
    )
)]
pub(crate) async fn rename_project_file(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<PathChange>,
) -> Result<Json<ProjectFile>, HttpError> {
    let (organization, file) = file(&state, id, signed.user_id, Action::EditDocuments).await?;
    let renamed = project_files::rename(&state.database, &file, &request.path).await?;
    tell_files(&state, organization, file.project_id).await;
    Ok(Json(renamed))
}

#[utoipa::path(
    delete,
    path = "/api/v1/project-files/{id}",
    tag = "documents",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the file.")),
    responses(
        (status = 204, description = "The file is deleted."),
        (status = 404, description = "The file does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn delete_project_file(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    let (organization, file) = file(&state, id, signed.user_id, Action::EditDocuments).await?;
    project_files::delete(&state.database, &state.library, id).await?;
    tracing::info!(user = %signed.user_id, file = %id, "Project file deleted");
    tell_files(&state, organization, file.project_id).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn document_organization(
    state: &AppState,
    document: Uuid,
    user: Uuid,
) -> Result<Uuid, HttpError> {
    let organization = documents::document_organization(&state.database, document)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(state, organization, user, Action::EditDocuments).await?;
    Ok(organization)
}

#[utoipa::path(
    patch,
    path = "/api/v1/documents/{id}",
    tag = "documents",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the document.")),
    request_body = PathChange,
    responses(
        (status = 200, description = "The document with its new path. It keeps its text, its history, and its tickets.", body = Document),
        (status = 400, description = "The path is not valid.", body = ApiError),
        (status = 404, description = "The document does not exist for this user.", body = ApiError),
        (status = 409, description = "The project has a file with this path.", body = ApiError)
    )
)]
pub(crate) async fn rename_document(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<PathChange>,
) -> Result<Json<Document>, HttpError> {
    let organization = document_organization(&state, id, signed.user_id).await?;
    let document = documents::rename_document(&state.database, id, &request.path)
        .await?
        .ok_or(HttpError::NotFound)?;
    tell_files(&state, organization, document.project_id).await;
    Ok(Json(document))
}

#[utoipa::path(
    delete,
    path = "/api/v1/documents/{id}",
    tag = "documents",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the document.")),
    responses(
        (status = 204, description = "The document is not in the project now. The server keeps its text and its history."),
        (status = 404, description = "The document does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn delete_document(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    let organization = document_organization(&state, id, signed.user_id).await?;
    let project = documents::delete_document(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    tracing::info!(user = %signed.user_id, document = %id, "Document deleted");
    tell_files(&state, organization, project).await;
    Ok(StatusCode::NO_CONTENT)
}
