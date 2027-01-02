use std::net::IpAddr;
use std::sync::Arc;
use std::time::Instant;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::from_fn_with_state;
use axum::response::IntoResponse;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use presswork_api::live::{ChatFile, ChatMessage, ServerMessage};
use presswork_api::{
    AcceptInvite, AccessToken, Anchor, ApiError, AssignedTask, AssignedTicket, ChecklistItem,
    ChecklistItemChange, Comment, CreatedAccessToken, CreatedInvite, Document, EditStep, EditText,
    Edition, FileState, Health, Joined, LabelStyle, LibraryFile, Membership, NewAccessToken,
    NewChecklistItem, NewComment, NewDocument, NewEdition, NewInvite, NewPassword, NewProject,
    NewRevision, NewTask, NewTaskTemplate, NewTasks, NewTicket, NewWork, PageMap, PageRange,
    PasswordChange, Project, ProjectChange, ProjectStage, ResetRequest, Revision, RevisionText,
    Role, SearchHit, Session, SignIn, SignedIn, Stage, StageChange, Status, Task, TaskChange,
    TaskState, TaskTemplate, TemplateStep, Ticket, TicketChange, TicketState, Work,
};
use presswork_api::{
    AddedIsbns, IsbnBook, IsbnForm, IsbnList, IsbnMark, ListedIsbn, NewIsbns, ProjectIsbns,
    TakeIsbn,
};
use presswork_api::{Annotation, AnnotationChange, AnnotationReply, NewAnnotation, PageArea};
use presswork_api::{
    AuditAction, AuditEvent, Backlink, BackupFile, BackupState, Channel, CreatedOrganization,
    FailedJob, JobCounts, Me, MeChange, Member, NewChannel, NewChannelMembers, NewChatMessage,
    NewDirectChannel, NewOrganization, Notification, NotificationKind, OffsiteState,
    OrganizationMember, OrganizationOverview, PendingInvite, ReadNotifications, Reference,
    ReferenceTarget, ResetLink, RoleChange, ServerOrganization, ServerOverview, ServerRoleChange,
    ServerUser, SummaryEmail,
};
use presswork_api::{
    CreatedProof, HouseStyleChange, HouseStyleText, NewProof, PathChange, ProjectFile, Proof,
    ProofComment, RecoveryCodes, TeamPackage, TwoFactorCode, TwoFactorSetup,
};
use presswork_api::{
    ItemState, ItemStateChange, Quotation, QuotationCheck, QuotationState, Removal, RemovedItems,
    RemovedPackage, RemovedProject, RemovedWikiPage,
};
use presswork_api::{Mention, MentionPlace, NewWikiPage, WikiMatch, WikiPage, WikiPageChange};
use presswork_api::{NewTextFix, TextFix};
use serde::Deserialize;
use sqlx::PgPool;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};
use uuid::Uuid;

use presswork_domain::{Action, allowed};

use crate::access::{self, authorize, authorize_project};
use crate::accounts::{AccountError, User};
use crate::annotations;
use crate::house_styles;
use crate::http::{Caller, ClientAddress, HttpError};
use crate::hub::Hub;
use crate::isbns;
use crate::jobs::Jobs;
use crate::keyed_requests;
use crate::library::{self, Library};
use crate::limits::{CommentLimits, SignInLimits};
use crate::links::Joiner;
use crate::live::Rhythm;
use crate::mail::{Mail, Mailer, invite_mail, reset_mail};
use crate::notifications::InboxQuery;
use crate::packages;
use crate::project_file_routes;
use crate::proof_routes;
use crate::quotations;
use crate::text_fixes;
use crate::tickets::TicketError;
use crate::{
    access_tokens, accounts, admin, audit, chat, chat_files, database, documents, drafts, links,
    notifications, references, revisions, server_admin, sessions, task_comments, tickets,
    two_factor, work,
};
use crate::{book_status, checklists, claude, permissions, removed, roles, task_templates, wiki};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_READ: usize = 200;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Presswork",
        description = "The API of the Presswork collaboration server."
    ),
    paths(
        live,
        ready,
        sign_in,
        list_sessions,
        end_session,
        change_password,
        start_two_factor,
        confirm_two_factor,
        turn_off_two_factor,
        create_access_token,
        list_access_tokens,
        revoke_access_token,
        accept_invite,
        request_password_reset,
        reset_password,
        create_invite,
        list_invites,
        revoke_invite,
        list_memberships,
        change_membership,
        remove_membership,
        list_audit,
        get_me,
        change_me,
        server_overview,
        server_organizations,
        create_server_organization,
        server_users,
        change_server_role,
        create_reset_link,
        server_jobs,
        organization_overview,
        list_organizations,
        list_projects,
        create_project,
        rename_project,
        roles::list_roles,
        roles::create_role,
        roles::edit_role,
        roles::delete_role,
        roles::list_project_members,
        roles::list_assigned_projects,
        roles::assign_project,
        roles::unassign_project,
        removed::list_removed,
        removed::set_project_state,
        removed::set_package_state,
        wiki::list_wiki_pages,
        wiki::search_wiki,
        wiki::create_wiki_page,
        wiki::change_wiki_page,
        wiki::set_wiki_page_state,
        list_stages,
        set_stage,
        list_tasks,
        list_assigned_tasks,
        create_task,
        update_task,
        delete_task,
        list_task_comments,
        add_task_comment,
        proof_routes::list_proofs,
        proof_routes::create_proof,
        proof_routes::put_proof_page,
        proof_routes::close_proof,
        proof_routes::list_proof_comments,
        text_fixes::list_text_fixes,
        text_fixes::fix_text,
        annotations::list_annotations,
        annotations::add_annotation,
        annotations::change_annotation,
        annotations::delete_annotation,
        annotations::add_reply,
        annotations::delete_reply,
        quotations::check_quotations,
        book_status::list_book_status,
        checklists::add_checklist_item,
        checklists::change_checklist_item,
        checklists::delete_checklist_item,
        task_templates::list_task_templates,
        task_templates::create_task_template,
        task_templates::replace_task_template,
        task_templates::delete_task_template,
        task_templates::create_tasks,
        claude::get_claude,
        claude::change_claude_limit,
        claude::permit_claude,
        claude::lift_table,
        claude::get_lifted_table,
        permissions::list_permissions,
        permissions::request_permission,
        permissions::answer_permission_request,
        house_styles::read_house_style,
        house_styles::write_house_style,
        isbns::list_isbns,
        isbns::add_isbns,
        isbns::remove_isbn,
        isbns::mark_isbn,
        isbns::free_isbn,
        isbns::list_project_isbns,
        isbns::take_isbn,
        packages::list_packages,
        packages::publish_package,
        packages::download_package,
        packages::delete_package,
        drafts::open_draft,
        list_revisions,
        create_revision,
        revision_text,
        list_edits,
        edit_text,
        list_tickets,
        list_project_tickets,
        list_assigned_tickets,
        create_ticket,
        add_ticket_comment,
        change_ticket,
        list_members,
        list_channels,
        create_channel,
        create_direct_channel,
        add_channel_members,
        post_chat_message,
        upload_chat_file,
        download_chat_file,
        remove_channel_member,
        find_number,
        list_notifications,
        read_notifications,
        list_documents,
        create_document,
        project_file_routes::list_project_files,
        project_file_routes::put_project_file,
        project_file_routes::download_project_file,
        project_file_routes::rename_project_file,
        project_file_routes::delete_project_file,
        project_file_routes::rename_document,
        project_file_routes::delete_document,
        list_works,
        create_work,
        add_edition,
        set_standard_edition,
        put_page_map,
        upload_file,
        download_file,
        search_library
    ),
    components(schemas(
        Health,
        Status,
        ApiError,
        SignIn,
        SignedIn,
        Session,
        PasswordChange,
        TwoFactorSetup,
        TwoFactorCode,
        RecoveryCodes,
        AccessToken,
        NewAccessToken,
        CreatedAccessToken,
        Role,
        AcceptInvite,
        Joined,
        NewPassword,
        ResetRequest,
        NewInvite,
        CreatedInvite,
        PendingInvite,
        OrganizationMember,
        RoleChange,
        AuditEvent,
        AuditAction,
        Me,
        MeChange,
        SummaryEmail,
        ServerOverview,
        JobCounts,
        BackupState,
        BackupFile,
        OffsiteState,
        ServerOrganization,
        NewOrganization,
        CreatedOrganization,
        ServerUser,
        ServerRoleChange,
        ResetLink,
        FailedJob,
        OrganizationOverview,
        Membership,
        Project,
        NewProject,
        ProjectChange,
        ItemState,
        ItemStateChange,
        Removal,
        RemovedItems,
        RemovedPackage,
        RemovedProject,
        RemovedWikiPage,
        WikiPage,
        WikiMatch,
        NewWikiPage,
        WikiPageChange,
        ProjectStage,
        Stage,
        StageChange,
        Task,
        TaskState,
        NewTask,
        TaskChange,
        ChecklistItem,
        NewChecklistItem,
        ChecklistItemChange,
        TaskTemplate,
        NewTaskTemplate,
        TemplateStep,
        NewTasks,
        Proof,
        NewProof,
        CreatedProof,
        ProofComment,
        HouseStyleText,
        HouseStyleChange,
        TeamPackage,
        Annotation,
        AnnotationChange,
        AnnotationReply,
        NewAnnotation,
        PageArea,
        TextFix,
        NewTextFix,
        AddedIsbns,
        IsbnBook,
        IsbnForm,
        IsbnList,
        IsbnMark,
        ListedIsbn,
        NewIsbns,
        ProjectIsbns,
        TakeIsbn,
        Quotation,
        QuotationState,
        QuotationCheck,
        ProjectFile,
        PathChange,
        Revision,
        NewRevision,
        RevisionText,
        EditStep,
        EditText,
        Ticket,
        TicketState,
        Comment,
        Anchor,
        NewTicket,
        NewComment,
        TicketChange,
        Member,
        Notification,
        NotificationKind,
        ReadNotifications,
        Channel,
        NewChannel,
        NewDirectChannel,
        NewChannelMembers,
        NewChatMessage,
        ChatMessage,
        ChatFile,
        Reference,
        ReferenceTarget,
        Mention,
        MentionPlace,
        Backlink,
        Document,
        NewDocument,
        Work,
        NewWork,
        Edition,
        NewEdition,
        PageMap,
        PageRange,
        LabelStyle,
        LibraryFile,
        FileState,
        SearchHit
    )),
    modifiers(&Bearer)
)]
struct Description;

struct Bearer;

impl Modify for Bearer {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
        );
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub database: PgPool,
    pub(crate) hub: Arc<Hub>,
    pub(crate) library: Library,
    pub(crate) jobs: Jobs,
    pub(crate) limits: Arc<SignInLimits>,
    pub(crate) trust_forwarded: bool,
    pub(crate) started_at: jiff::Timestamp,
    pub(crate) backups: Option<crate::backup::Schedule>,
    pub(crate) mailer: Option<Arc<dyn Mailer>>,
    pub(crate) public_url: Option<String>,
    pub(crate) reset_limits: Arc<SignInLimits>,
    pub(crate) comment_limits: Arc<CommentLimits>,
    pub(crate) rhythm: Rhythm,
    pub(crate) claude: Option<presswork_ai::Claude>,
}

impl AppState {
    #[must_use]
    pub fn new(database: PgPool, library: Library) -> Self {
        Self {
            database,
            hub: Arc::default(),
            library,
            jobs: Jobs::default(),
            limits: Arc::default(),
            trust_forwarded: false,
            started_at: jiff::Timestamp::now(),
            backups: None,
            mailer: None,
            public_url: None,
            reset_limits: Arc::default(),
            comment_limits: Arc::default(),
            rhythm: Rhythm::default(),
            claude: None,
        }
    }

    #[must_use]
    pub fn with_trust_forwarded(self, trust_forwarded: bool) -> Self {
        Self {
            trust_forwarded,
            ..self
        }
    }

    #[must_use]
    pub fn with_claude(self, claude: Option<presswork_ai::Claude>) -> Self {
        Self { claude, ..self }
    }

    #[must_use]
    pub fn with_backups(self, backups: Option<crate::backup::Schedule>) -> Self {
        Self { backups, ..self }
    }

    #[must_use]
    pub fn with_mail(self, mailer: Option<Arc<dyn Mailer>>, public_url: Option<String>) -> Self {
        Self {
            mailer,
            public_url,
            ..self
        }
    }

    fn mail(&self, mail: Mail, kind: &'static str) -> bool {
        let Some(mailer) = &self.mailer else {
            return false;
        };
        crate::mail::deliver(mailer, mail, kind);
        true
    }

    pub fn start_workers(&self) {
        crate::jobs::start(self);
        removed::start(self.database.clone(), self.library.clone());
        if let Some(mailer) = &self.mailer {
            crate::summaries::start(
                self.database.clone(),
                mailer.clone(),
                self.public_url.clone(),
            );
        }
    }
}

fn server_routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/me", get(get_me).patch(change_me))
        .route("/api/v1/server/overview", get(server_overview))
        .route(
            "/api/v1/server/organizations",
            get(server_organizations).post(create_server_organization),
        )
        .route("/api/v1/server/users", get(server_users))
        .route("/api/v1/server/users/{id}", patch(change_server_role))
        .route(
            "/api/v1/server/users/{id}/password-reset",
            post(create_reset_link),
        )
        .route("/api/v1/server/jobs", get(server_jobs))
}

fn chat_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/organizations/{id}/channels",
            get(list_channels).post(create_channel),
        )
        .route(
            "/api/v1/organizations/{id}/direct-channels",
            post(create_direct_channel),
        )
        .route("/api/v1/channels/{id}/members", post(add_channel_members))
        .route("/api/v1/channels/{id}/messages", post(post_chat_message))
        .route(
            "/api/v1/channels/{id}/files",
            post(upload_chat_file).layer(DefaultBodyLimit::max(chat_files::MAX_FILE_BYTES)),
        )
        .route("/api/v1/chat-files/{id}", get(download_chat_file))
        .route(
            "/api/v1/channels/{id}/members/{user}",
            delete(remove_channel_member),
        )
}

fn library_routes() -> Router<AppState> {
    Router::new()
        .merge(book_status::routes())
        .merge(checklists::routes())
        .merge(task_templates::routes())
        .merge(claude::routes())
        .merge(permissions::routes())
        .merge(roles::routes())
        .merge(house_styles::routes())
        .merge(isbns::routes())
        .merge(quotations::routes())
        .merge(annotations::routes())
        .merge(text_fixes::routes())
        .merge(packages::routes())
        .merge(drafts::routes())
}

fn task_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/projects/{id}/tasks",
            get(list_tasks).post(create_task),
        )
        .route("/api/v1/tasks", get(list_assigned_tasks))
        .route("/api/v1/tasks/{id}", patch(update_task).delete(delete_task))
        .route(
            "/api/v1/tasks/{id}/comments",
            get(list_task_comments).post(add_task_comment),
        )
}

pub fn router(state: AppState) -> Router {
    routes()
        .layer(from_fn_with_state(state.clone(), keyed_requests::once))
        .with_state(state)
}

fn project_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/organizations/{id}/projects",
            get(list_projects).post(create_project),
        )
        .route("/api/v1/projects/{id}", patch(rename_project))
        .route("/api/v1/organizations/{id}/stages", get(list_stages))
        .route("/api/v1/projects/{id}/stage", put(set_stage))
        .merge(removed::routes())
        .merge(wiki::routes())
}

fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/health/live", get(live))
        .route("/api/v1/health/ready", get(ready))
        .route("/api/v1/openapi.json", get(openapi))
        .route("/api/v1/sessions", post(sign_in).get(list_sessions))
        .route("/api/v1/sessions/{id}", delete(end_session))
        .route("/api/v1/me/password", post(change_password))
        .route("/api/v1/me/two-factor/setup", post(start_two_factor))
        .route("/api/v1/me/two-factor", post(confirm_two_factor))
        .route("/api/v1/me/two-factor/off", post(turn_off_two_factor))
        .route(
            "/api/v1/access-tokens",
            get(list_access_tokens).post(create_access_token),
        )
        .route("/api/v1/access-tokens/{id}", delete(revoke_access_token))
        .merge(server_routes())
        .route("/api/v1/invites/{token}/accept", post(accept_invite))
        .route("/api/v1/password-resets", post(request_password_reset))
        .route("/api/v1/password-resets/{token}", post(reset_password))
        .route(
            "/api/v1/organizations/{id}/invites",
            post(create_invite).get(list_invites),
        )
        .route(
            "/api/v1/organizations/{id}/invites/{invite}",
            delete(revoke_invite),
        )
        .route(
            "/api/v1/organizations/{id}/memberships",
            get(list_memberships),
        )
        .route("/api/v1/organizations/{id}/audit", get(list_audit))
        .route(
            "/api/v1/organizations/{id}/overview",
            get(organization_overview),
        )
        .route(
            "/api/v1/organizations/{id}/memberships/{user}",
            patch(change_membership).delete(remove_membership),
        )
        .route("/api/v1/organizations", get(list_organizations))
        .merge(project_routes())
        .merge(task_routes())
        .merge(proof_routes::routes())
        .merge(project_file_routes::routes())
        .merge(library_routes())
        .route(
            "/api/v1/documents/{id}/tickets",
            get(list_tickets).post(create_ticket),
        )
        .route("/api/v1/projects/{id}/tickets", get(list_project_tickets))
        .route("/api/v1/tickets", get(list_assigned_tickets))
        .route(
            "/api/v1/projects/{id}/revisions",
            get(list_revisions).post(create_revision),
        )
        .route(
            "/api/v1/revisions/{id}/documents/{document}",
            get(revision_text),
        )
        .route("/api/v1/documents/{id}/edits", get(list_edits))
        .route("/api/v1/documents/{id}/edits/{sequence}", get(edit_text))
        .route("/api/v1/tickets/{id}", patch(change_ticket))
        .route("/api/v1/tickets/{id}/comments", post(add_ticket_comment))
        .route("/api/v1/organizations/{id}/members", get(list_members))
        .merge(chat_routes())
        .route(
            "/api/v1/organizations/{id}/numbers/{number}",
            get(find_number),
        )
        .route("/api/v1/notifications", get(list_notifications))
        .route("/api/v1/notifications/read", post(read_notifications))
        .route(
            "/api/v1/projects/{id}/documents",
            get(list_documents).post(create_document),
        )
        .route(
            "/api/v1/organizations/{id}/works",
            get(list_works).post(create_work),
        )
        .route("/api/v1/works/{id}/editions", post(add_edition))
        .route("/api/v1/editions/{id}/standard", post(set_standard_edition))
        .route(
            "/api/v1/editions/{id}/file",
            get(download_file)
                .put(upload_file)
                .layer(DefaultBodyLimit::max(library::MAX_FILE_BYTES)),
        )
        .route("/api/v1/editions/{id}/page-map", put(put_page_map))
        .route(
            "/api/v1/organizations/{id}/library/search",
            get(search_library),
        )
        .route("/api/v1/live", get(crate::live::upgrade))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations",
    tag = "organizations",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The organizations of the user, with the role in each.", body = [Membership]),
        (status = 401, description = "The request has no valid session.", body = ApiError)
    )
)]
async fn list_organizations(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<Vec<Membership>>, HttpError> {
    Ok(Json(
        work::memberships(&state.database, signed.user_id).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/projects",
    tag = "projects",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The projects of the organization.", body = [Project]),
        (status = 401, description = "The request has no valid session.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
async fn list_projects(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Project>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(
        work::projects(&state.database, id, signed.user_id).await?,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/projects",
    tag = "projects",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = NewProject,
    responses(
        (status = 201, description = "The new project.", body = Project),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 403, description = "Only administrators make projects.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
async fn create_project(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewProject>,
) -> Result<(StatusCode, Json<Project>), HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageProjects).await?;
    let project = work::create_project(&state.database, id, &request.name).await?;
    removed::tell_projects(&state, id).await;
    Ok((StatusCode::CREATED, Json(project)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/projects/{id}",
    tag = "projects",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    request_body = ProjectChange,
    responses(
        (status = 200, description = "The renamed project.", body = Project),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 403, description = "Only administrators rename projects.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
async fn rename_project(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<ProjectChange>,
) -> Result<Json<Project>, HttpError> {
    let organization =
        authorize_project(&state, id, signed.user_id, Action::ManageProjects).await?;
    let project = work::rename_project(&state.database, id, &request.name).await?;
    removed::tell_projects(&state, organization).await;
    Ok(Json(project))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/stages",
    tag = "projects",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The stage of each project that has one. A project without a stage is at the manuscript stage.", body = [ProjectStage]),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
async fn list_stages(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ProjectStage>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(
        work::stages(&state.database, id, signed.user_id).await?,
    ))
}

#[utoipa::path(
    put,
    path = "/api/v1/projects/{id}/stage",
    tag = "projects",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    request_body = StageChange,
    responses(
        (status = 200, description = "The new stage of the project.", body = ProjectStage),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
async fn set_stage(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<StageChange>,
) -> Result<Json<ProjectStage>, HttpError> {
    authorize_project(&state, id, signed.user_id, Action::WriteTasks).await?;
    Ok(Json(work::set_stage(&state.database, id, &request).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/projects/{id}/documents",
    tag = "documents",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    responses(
        (status = 200, description = "The documents of the project, in the sequence of their paths.", body = [Document]),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
async fn list_documents(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Document>>, HttpError> {
    authorize_project(&state, id, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(documents::documents(&state.database, id).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/projects/{id}/documents",
    tag = "documents",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    request_body = NewDocument,
    responses(
        (status = 201, description = "The new document. It is empty.", body = Document),
        (status = 400, description = "The path is not valid.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError),
        (status = 409, description = "The project has a document with this path.", body = ApiError)
    )
)]
async fn create_document(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewDocument>,
) -> Result<(StatusCode, Json<Document>), HttpError> {
    authorize_project(&state, id, signed.user_id, Action::EditDocuments).await?;
    let document =
        documents::create_document(&state.database, id, signed.user_id, &request.path).await?;
    project_file_routes::tell_files(&state, id).await;
    Ok((StatusCode::CREATED, Json(document)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/works",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The works of the library of the organization, in the sequence of their titles.", body = [Work]),
        (status = 401, description = "The request has no valid session.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
async fn list_works(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Work>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadLibrary).await?;
    Ok(Json(library::works(&state.database, id).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/works",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = NewWork,
    responses(
        (status = 201, description = "The new work. It has no file.", body = Work),
        (status = 400, description = "A value is not valid.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError),
        (status = 409, description = "The organization has a work with this citation key.", body = ApiError)
    )
)]
async fn create_work(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewWork>,
) -> Result<(StatusCode, Json<Work>), HttpError> {
    authorize(&state, id, signed.user_id, Action::AddToLibrary).await?;
    let work = library::create_work(&state.database, id, signed.user_id, &request).await?;
    Ok((StatusCode::CREATED, Json(work)))
}

#[utoipa::path(
    post,
    path = "/api/v1/works/{id}/editions",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the work.")),
    request_body = NewEdition,
    responses(
        (status = 201, description = "The new edition. It has no file, and it is not the standard edition.", body = Edition),
        (status = 400, description = "A value is not valid.", body = ApiError),
        (status = 404, description = "The work does not exist for this user.", body = ApiError)
    )
)]
async fn add_edition(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewEdition>,
) -> Result<(StatusCode, Json<Edition>), HttpError> {
    let organization = library::work_organization(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(&state, organization, signed.user_id, Action::AddToLibrary).await?;
    let edition = library::add_edition(&state.database, id, &request).await?;
    Ok((StatusCode::CREATED, Json(edition)))
}

async fn edition_owner(
    state: &AppState,
    edition: Uuid,
    user: Uuid,
) -> Result<(Uuid, Uuid, Uuid), HttpError> {
    let (organization, work) = library::edition_owner(&state.database, edition)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(state, organization, user, Action::AddToLibrary).await?;
    Ok((organization, work, edition))
}

#[utoipa::path(
    post,
    path = "/api/v1/editions/{id}/standard",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the edition.")),
    responses(
        (status = 200, description = "The work. This edition is now its standard edition.", body = Work),
        (status = 404, description = "The edition does not exist for this user.", body = ApiError)
    )
)]
async fn set_standard_edition(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Work>, HttpError> {
    edition_owner(&state, id, signed.user_id).await?;
    Ok(Json(library::set_standard(&state.database, id).await?))
}

#[utoipa::path(
    put,
    path = "/api/v1/editions/{id}/page-map",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the edition.")),
    request_body = PageMap,
    responses(
        (status = 200, description = "The work. The pages of the edition have new printed page numbers.", body = Work),
        (status = 400, description = "A correction is not valid, or the edition has no file with text.", body = ApiError),
        (status = 404, description = "The edition does not exist for this user.", body = ApiError)
    )
)]
async fn put_page_map(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<PageMap>,
) -> Result<Json<Work>, HttpError> {
    edition_owner(&state, id, signed.user_id).await?;
    Ok(Json(
        library::set_page_map(&state.database, id, &request.corrections).await?,
    ))
}

#[utoipa::path(
    put,
    path = "/api/v1/editions/{id}/file",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the edition.")),
    request_body(
        description = "The PDF file of the edition. The limit is 64 MiB. A new file takes the place of the old file.",
        content(("application/pdf"))
    ),
    responses(
        (status = 202, description = "The work with the file in the state `reading`. A job reads the text of the pages, and the WebSocket notifies the members when the file is ready.", body = Work),
        (status = 400, description = "The file is not a PDF file that the server can read, or it is encrypted.", body = ApiError),
        (status = 404, description = "The edition does not exist for this user.", body = ApiError),
        (status = 413, description = "The file is larger than 64 MiB.")
    )
)]
async fn upload_file(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    file: Bytes,
) -> Result<(StatusCode, Json<Work>), HttpError> {
    let owner = edition_owner(&state, id, signed.user_id).await?;
    let work = state
        .library
        .add_file(&state.database, owner, signed.user_id, file)
        .await?;
    state.jobs.wake();
    Ok((StatusCode::ACCEPTED, Json(work)))
}

#[utoipa::path(
    get,
    path = "/api/v1/editions/{id}/file",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the edition.")),
    responses(
        (status = 200, description = "The PDF file of the edition. If the server found text with OCR, this is the copy with that text.", content_type = "application/pdf"),
        (status = 404, description = "The edition does not exist for this user, or it has no file.", body = ApiError)
    )
)]
async fn download_file(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, HttpError> {
    let (organization, _) = library::edition_owner(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(&state, organization, signed.user_id, Action::ReadLibrary).await?;
    let file = state
        .library
        .file(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        file,
    ))
}

pub(crate) async fn tell_chat(state: &AppState, message: &ChatMessage) {
    let readers = match chat::readers(&state.database, message.channel).await {
        Ok(readers) => readers,
        Err(error) => {
            tracing::error!(%error, "The server cannot find the readers of a channel");
            return;
        }
    };
    let thread = match message.reply_to {
        Some(first) => chat::thread_people(&state.database, first).await,
        None => Ok(Vec::new()),
    };
    let thread = thread.unwrap_or_else(|error| {
        tracing::error!(%error, "The server cannot find the persons of a thread");
        Vec::new()
    });
    let thread = thread
        .into_iter()
        .filter(|person| readers.iter().any(|reader| reader.id == *person));
    let mentioned = tickets::mentioned(&message.text, &readers);
    let recipients = notifications::for_chat(thread, message.author, &mentioned);
    match notifications::notify_chat(&state.database, message, &recipients).await {
        Ok(sent) => {
            for (user, notification) in sent {
                state.hub.notify_chat(user, notification).await;
            }
        }
        Err(error) => tracing::error!(%error, "The server cannot store a notification"),
    }
}

#[derive(Debug, Deserialize)]
struct LibraryQuery {
    q: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/library/search",
    tag = "library",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("q" = String, Query, description = "The words to find. Each page in the result has all the words.")
    ),
    responses(
        (status = 200, description = "The pages with the words. The best matches come first.", body = [SearchHit]),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
async fn search_library(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Query(query): Query<LibraryQuery>,
) -> Result<Json<Vec<SearchHit>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadLibrary).await?;
    Ok(Json(
        state.library.search(&state.database, id, &query.q).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/projects/{id}/tasks",
    tag = "tasks",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    responses(
        (status = 200, description = "The tasks of the project.", body = [Task]),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
async fn list_tasks(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Task>>, HttpError> {
    authorize_project(&state, id, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(work::tasks(&state.database, id).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/tasks",
    tag = "tasks",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The open tasks of the user in all projects. The task with the earliest due date is first.", body = [AssignedTask])
    )
)]
async fn list_assigned_tasks(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<Vec<AssignedTask>>, HttpError> {
    Ok(Json(
        work::assigned_tasks(&state.database, signed.user_id).await?,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/projects/{id}/tasks",
    tag = "tasks",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the project."),
        ("Idempotency-Key" = Option<Uuid>, Header, description = "A UUID of your own. If you send the same request again with this key, the server makes no second item, and gives the first answer. The server keeps a key for 30 days.")
    ),
    request_body = NewTask,
    responses(
        (status = 201, description = "The new task. Its state is to_do.", body = Task),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
async fn create_task(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewTask>,
) -> Result<(StatusCode, Json<Task>), HttpError> {
    authorize_project(&state, id, signed.user_id, Action::WriteTasks).await?;
    let task = work::create_task(&state.database, id, signed.user_id, &request).await?;
    tell_assigned(&state, &task, None, signed.user_id).await;
    Ok((StatusCode::CREATED, Json(task)))
}

pub(crate) async fn tell_assigned(
    state: &AppState,
    task: &Task,
    previous: Option<Uuid>,
    actor: Uuid,
) {
    let Some(assignee) = notifications::new_assignee(task.assignee_id, previous, actor) else {
        return;
    };
    let recipients = [(assignee, NotificationKind::TaskAssigned)];
    tell_task(state, task.id, None, actor, &recipients).await;
}

async fn tell_task(
    state: &AppState,
    task: Uuid,
    comment: Option<Uuid>,
    actor: Uuid,
    recipients: &[(Uuid, NotificationKind)],
) {
    match notifications::notify_task(&state.database, task, comment, actor, recipients).await {
        Ok(sent) => {
            for (user, notification) in sent {
                let message = ServerMessage::Notified {
                    notification: Box::new(notification),
                };
                state
                    .hub
                    .tell_user_since(user, presswork_api::live::TASK_PROTOCOL, &message)
                    .await;
            }
        }
        Err(error) => tracing::error!(%error, "The server cannot store a notification"),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/tasks/{id}/comments",
    tag = "tasks",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the task.")),
    responses(
        (status = 200, description = "The comments on the task, the oldest first.", body = [Comment]),
        (status = 404, description = "The task does not exist for this user.", body = ApiError)
    )
)]
async fn list_task_comments(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Comment>>, HttpError> {
    let (project, _) = work::task_owner(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize_project(&state, project, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(task_comments::comments(&state.database, id).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/tasks/{id}/comments",
    tag = "tasks",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the task."),
        ("Idempotency-Key" = Option<Uuid>, Header, description = "A UUID of your own. If you send the same request again with this key, the server makes no second item, and gives the first answer. The server keeps a key for 30 days.")
    ),
    request_body = NewComment,
    responses(
        (status = 201, description = "The new comment.", body = Comment),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 404, description = "The task does not exist for this user.", body = ApiError)
    )
)]
async fn add_task_comment(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewComment>,
) -> Result<(StatusCode, Json<Comment>), HttpError> {
    let (project, _) = work::task_owner(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize_project(&state, project, signed.user_id, Action::WriteTasks).await?;
    let members = work::project_members(&state.database, project).await?;
    let comment = task_comments::add(&state.database, id, signed.user_id, &request.text).await?;
    let participants = task_comments::participants(&state.database, id).await?;
    let mentioned = tickets::mentioned(&comment.text, &members);
    let recipients = notifications::recipients(participants, signed.user_id, &mentioned);
    tell_task(&state, id, Some(comment.id), signed.user_id, &recipients).await;
    Ok((StatusCode::CREATED, Json(comment)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/tasks/{id}",
    tag = "tasks",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the task.")),
    request_body = TaskChange,
    responses(
        (status = 200, description = "The changed task.", body = Task),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 404, description = "The task does not exist for this user.", body = ApiError)
    )
)]
async fn update_task(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<TaskChange>,
) -> Result<Json<Task>, HttpError> {
    let (project, _) = work::task_owner(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize_project(&state, project, signed.user_id, Action::WriteTasks).await?;
    let changed = work::update_task(&state.database, id, &request).await?;
    tell_assigned(
        &state,
        &changed.task,
        changed.previous_assignee,
        signed.user_id,
    )
    .await;
    Ok(Json(changed.task))
}

#[utoipa::path(
    delete,
    path = "/api/v1/tasks/{id}",
    tag = "tasks",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the task.")),
    responses(
        (status = 204, description = "The task is deleted."),
        (status = 403, description = "A member can delete only the tasks that the member made.", body = ApiError),
        (status = 404, description = "The task does not exist for this user.", body = ApiError)
    )
)]
async fn delete_task(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    let (project, creator) = work::task_owner(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    let own = creator == Some(signed.user_id);
    authorize_project(&state, project, signed.user_id, Action::DeleteTask { own }).await?;
    work::delete_task(&state.database, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn document_project(state: &AppState, document_id: Uuid) -> Result<Uuid, HttpError> {
    documents::document_project(&state.database, document_id)
        .await?
        .ok_or(HttpError::NotFound)
}

/// A page of the wiki has a history too.
async fn authorize_history(state: &AppState, document: Uuid, user: Uuid) -> Result<(), HttpError> {
    let page = wiki::place(&state.database, document, user).await;
    if page.map_err(access::internal)?.is_some() {
        return Ok(());
    }
    let project = document_project(state, document).await?;
    authorize_project(state, project, user, Action::ReadProjects).await?;
    Ok(())
}

async fn ticket_project(state: &AppState, ticket_id: Uuid) -> Result<Uuid, HttpError> {
    let (project, _) = tickets::ticket_place(&state.database, ticket_id)
        .await?
        .ok_or(HttpError::NotFound)?;
    Ok(project)
}

async fn announce(state: &AppState, ticket: &Ticket) {
    let message = ServerMessage::TicketChanged {
        ticket: Box::new(ticket.clone()),
    };
    state.hub.tell_document(ticket.document_id, &message).await;
}

#[utoipa::path(
    get,
    path = "/api/v1/projects/{id}/revisions",
    tag = "revisions",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    responses(
        (status = 200, description = "The revisions of the project, the newest first.", body = [Revision]),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
async fn list_revisions(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Revision>>, HttpError> {
    authorize_project(&state, id, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(revisions::revisions(&state.database, id).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/projects/{id}/revisions",
    tag = "revisions",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    request_body = NewRevision,
    responses(
        (status = 201, description = "The new revision. It records the stored version of each document of the project.", body = Revision),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
async fn create_revision(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewRevision>,
) -> Result<(StatusCode, Json<Revision>), HttpError> {
    authorize_project(&state, id, signed.user_id, Action::EditDocuments).await?;
    let revision =
        revisions::create_revision(&state.database, id, signed.user_id, &request.message).await?;
    Ok((StatusCode::CREATED, Json(revision)))
}

#[utoipa::path(
    get,
    path = "/api/v1/revisions/{id}/documents/{document}",
    tag = "revisions",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the revision."),
        ("document" = Uuid, Path, description = "The ID of the document.")
    ),
    responses(
        (status = 200, description = "The text of the document at the revision.", body = RevisionText),
        (status = 404, description = "The revision does not exist for this user, or the document did not exist at the revision.", body = ApiError)
    )
)]
async fn revision_text(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, document)): Path<(Uuid, Uuid)>,
) -> Result<Json<RevisionText>, HttpError> {
    let project = revisions::revision_project(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize_project(&state, project, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(
        revisions::text_at(&state.database, id, document).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/documents/{id}/edits",
    tag = "revisions",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the document.")),
    responses(
        (status = 200, description = "The edit steps of the document, the oldest first. A step is a sequence of stored updates of one author with less than 5 minutes between them. The list has the newest 1000 steps.", body = [EditStep]),
        (status = 404, description = "The document does not exist for this user.", body = ApiError)
    )
)]
async fn list_edits(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<EditStep>>, HttpError> {
    authorize_history(&state, id, signed.user_id).await?;
    Ok(Json(revisions::edit_steps(&state.database, id).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/documents/{id}/edits/{sequence}",
    tag = "revisions",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the document."),
        ("sequence" = i64, Path, description = "The sequence number of a stored update.")
    ),
    responses(
        (status = 200, description = "The text of the document after the stored updates to this sequence number.", body = EditText),
        (status = 404, description = "The document does not exist for this user.", body = ApiError)
    )
)]
async fn edit_text(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, sequence)): Path<(Uuid, i64)>,
) -> Result<Json<EditText>, HttpError> {
    authorize_history(&state, id, signed.user_id).await?;
    Ok(Json(
        revisions::text_after(&state.database, id, sequence).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/documents/{id}/tickets",
    tag = "tickets",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the document.")),
    responses(
        (status = 200, description = "The tickets of the document, with their comments.", body = [Ticket]),
        (status = 404, description = "The document does not exist for this user.", body = ApiError)
    )
)]
async fn list_tickets(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Ticket>>, HttpError> {
    let project = document_project(&state, id).await?;
    authorize_project(&state, project, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(tickets::tickets(&state.database, id).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/projects/{id}/tickets",
    tag = "tickets",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the project.")),
    responses(
        (status = 200, description = "The open tickets of all documents of the project, with their comments, in the sequence of the paths.", body = [Ticket]),
        (status = 404, description = "The project does not exist for this user.", body = ApiError)
    )
)]
async fn list_project_tickets(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Ticket>>, HttpError> {
    authorize_project(&state, id, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(tickets::open_tickets(&state.database, id).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/tickets",
    tag = "tickets",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The open tickets that are assigned to the user, in all projects, with their comments.", body = [AssignedTicket])
    )
)]
async fn list_assigned_tickets(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<Vec<AssignedTicket>>, HttpError> {
    Ok(Json(
        tickets::assigned_tickets(&state.database, signed.user_id).await?,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/documents/{id}/tickets",
    tag = "tickets",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the document."),
        ("Idempotency-Key" = Option<Uuid>, Header, description = "A UUID of your own. If you send the same request again with this key, the server makes no second item, and gives the first answer. The server keeps a key for 30 days.")
    ),
    request_body = NewTicket,
    responses(
        (status = 201, description = "The new ticket. Its state is open, and its text is the first comment.", body = Ticket),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 404, description = "The document does not exist for this user.", body = ApiError)
    )
)]
async fn create_ticket(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewTicket>,
) -> Result<(StatusCode, Json<Ticket>), HttpError> {
    let project = document_project(&state, id).await?;
    authorize_project(&state, project, signed.user_id, Action::WriteTickets).await?;
    let members = work::project_members(&state.database, project).await?;
    let ticket = tickets::create_ticket(&state.database, id, signed.user_id, &request).await?;
    announce(&state, &ticket).await;
    tell_commented(&state, &ticket, signed.user_id, &request.text, &members).await;
    Ok((StatusCode::CREATED, Json(ticket)))
}

async fn tell_commented(
    state: &AppState,
    ticket: &Ticket,
    actor: Uuid,
    text: &str,
    members: &[Member],
) {
    let mentioned = tickets::mentioned(text, members);
    let recipients = notifications::for_comment(ticket, actor, &mentioned);
    let comment = ticket.comments.last().map(|comment| comment.id);
    tell(state, ticket.id, comment, actor, &recipients).await;
}

async fn tell(
    state: &AppState,
    ticket: Uuid,
    comment: Option<Uuid>,
    actor: Uuid,
    recipients: &[(Uuid, NotificationKind)],
) {
    match notifications::notify(&state.database, ticket, comment, actor, recipients).await {
        Ok(sent) => {
            for (user, notification) in sent {
                let message = ServerMessage::Notified {
                    notification: Box::new(notification),
                };
                state
                    .hub
                    .tell_user_since(user, presswork_api::live::INBOX_PROTOCOL, &message)
                    .await;
            }
        }
        Err(error) => tracing::error!(%error, "The server cannot store a notification"),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/tickets/{id}/comments",
    tag = "tickets",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the ticket."),
        ("Idempotency-Key" = Option<Uuid>, Header, description = "A UUID of your own. If you send the same request again with this key, the server makes no second item, and gives the first answer. The server keeps a key for 30 days.")
    ),
    request_body = NewComment,
    responses(
        (status = 201, description = "The ticket with the new comment.", body = Ticket),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 404, description = "The ticket does not exist for this user.", body = ApiError)
    )
)]
async fn add_ticket_comment(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewComment>,
) -> Result<(StatusCode, Json<Ticket>), HttpError> {
    let project = ticket_project(&state, id).await?;
    authorize_project(&state, project, signed.user_id, Action::WriteTickets).await?;
    let members = work::project_members(&state.database, project).await?;
    let ticket = tickets::add_comment(&state.database, id, signed.user_id, &request.text).await?;
    announce(&state, &ticket).await;
    tell_commented(&state, &ticket, signed.user_id, &request.text, &members).await;
    Ok((StatusCode::CREATED, Json(ticket)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/tickets/{id}",
    tag = "tickets",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the ticket.")),
    request_body = TicketChange,
    responses(
        (status = 200, description = "The changed ticket.", body = Ticket),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 404, description = "The ticket does not exist for this user.", body = ApiError)
    )
)]
async fn change_ticket(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<TicketChange>,
) -> Result<Json<Ticket>, HttpError> {
    let project = ticket_project(&state, id).await?;
    authorize_project(&state, project, signed.user_id, Action::WriteTickets).await?;
    let changed = tickets::change_ticket(&state.database, id, project, &request).await?;
    announce(&state, &changed.ticket).await;
    if let Some(assignee) = notifications::for_change(&changed, signed.user_id) {
        let recipients = [(assignee, NotificationKind::Assigned)];
        tell(&state, id, None, signed.user_id, &recipients).await;
    }
    Ok(Json(changed.ticket))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/members",
    tag = "organizations",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The members of the organization, in name order.", body = [Member]),
        (status = 404, description = "The organization does not exist for this user.", body = ApiError)
    )
)]
async fn list_members(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Member>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadProjects).await?;
    Ok(Json(work::members(&state.database, id).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/channels",
    tag = "chat",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The chat channels of the organization: general first, then the others by name.", body = [Channel]),
        (status = 404, description = "The organization does not exist for this user.", body = ApiError)
    )
)]
async fn list_channels(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Channel>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::UseChat).await?;
    Ok(Json(
        chat::channels(&state.database, id, signed.user_id).await?,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/channels",
    tag = "chat",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = NewChannel,
    responses(
        (status = 201, description = "The new channel. All members of the organization can read and write it. Only the members of a private channel can see it, and its first member is the user.", body = Channel),
        (status = 400, description = "The name is not valid.", body = ApiError),
        (status = 404, description = "The organization does not exist for this user.", body = ApiError),
        (status = 409, description = "The organization has a channel with this name.", body = ApiError)
    )
)]
async fn create_channel(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewChannel>,
) -> Result<(StatusCode, Json<Channel>), HttpError> {
    authorize(&state, id, signed.user_id, Action::UseChat).await?;
    let channel = chat::create_channel(
        &state.database,
        id,
        signed.user_id,
        &request.name,
        request.private,
    )
    .await?;
    if channel.private {
        state.hub.add_channel(signed.user_id, channel.clone()).await;
    }
    Ok((StatusCode::CREATED, Json(channel)))
}

#[utoipa::path(
    post,
    path = "/api/v1/channels/{id}/members",
    tag = "chat",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of a private channel.")),
    request_body = NewChannelMembers,
    responses(
        (status = 200, description = "The channel with its members. The server sends ChannelAdded to the live connections of each new member.", body = Channel),
        (status = 400, description = "The channel is not private, or a person is not a member of the organization.", body = ApiError),
        (status = 404, description = "The channel does not exist for this user.", body = ApiError)
    )
)]
async fn add_channel_members(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewChannelMembers>,
) -> Result<Json<Channel>, HttpError> {
    let organization = chat::channel_organization(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(&state, organization, signed.user_id, Action::UseChat).await?;
    let grown = chat::add_members(&state.database, id, signed.user_id, &request.members).await?;
    for member in &grown.added {
        match chat::channel_for(&state.database, id, *member).await {
            Ok(Some(channel)) => state.hub.add_channel(*member, channel).await,
            Ok(None) => {}
            Err(error) => {
                tracing::error!(%error, "The server cannot notify a member about a channel");
            }
        }
    }
    Ok(Json(grown.channel))
}

#[utoipa::path(
    delete,
    path = "/api/v1/channels/{id}/members/{user}",
    tag = "chat",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of a private channel."),
        ("user" = Uuid, Path, description = "The ID of the member to remove. Use the ID of the user to leave the channel.")
    ),
    responses(
        (status = 204, description = "The person is not a member of the channel now. The server sends ChannelRemoved to the live connections of that person."),
        (status = 400, description = "The channel is not private.", body = ApiError),
        (status = 404, description = "The channel or the member does not exist for this user.", body = ApiError),
        (status = 409, description = "The person is the last member of the channel.", body = ApiError)
    )
)]
async fn remove_channel_member(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, user)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, HttpError> {
    let organization = chat::channel_organization(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(&state, organization, signed.user_id, Action::UseChat).await?;
    let organization = chat::remove_member(&state.database, id, signed.user_id, user).await?;
    state.hub.remove_from_channel(user, organization, id).await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/channels/{id}/messages",
    tag = "chat",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the channel."),
        ("Idempotency-Key" = Option<Uuid>, Header, description = "A UUID of your own. If you send the same request again with this key, the server makes no second item, and gives the first answer. The server keeps a key for 30 days.")
    ),
    request_body = NewChatMessage,
    responses(
        (status = 201, description = "The new message. The server sends it with Said to the live connections that joined the channel.", body = ChatMessage),
        (status = 400, description = "The text is not valid, or the reply does not answer a message of the channel that is not a reply.", body = ApiError),
        (status = 404, description = "The channel does not exist for this user.", body = ApiError)
    )
)]
async fn post_chat_message(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewChatMessage>,
) -> Result<(StatusCode, Json<ChatMessage>), HttpError> {
    let organization = chat::channel_organization(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(&state, organization, signed.user_id, Action::UseChat).await?;
    if !chat::may_use(&state.database, id, signed.user_id).await? {
        return Err(HttpError::NotFound);
    }
    let message = chat::post(
        &state.database,
        id,
        signed.user_id,
        &request.text,
        request.reply_to,
    )
    .await?;
    state.hub.announce(message.clone()).await;
    tell_chat(&state, &message).await;
    Ok((StatusCode::CREATED, Json(message)))
}

#[derive(Debug, Deserialize)]
struct FileQuery {
    name: String,
    reply_to: Option<Uuid>,
}

#[utoipa::path(
    post,
    path = "/api/v1/channels/{id}/files",
    tag = "chat",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the channel."),
        ("name" = String, Query, description = "The name of the file. The server keeps only the last part of a path."),
        ("reply_to" = Option<Uuid>, Query, description = "The message that the file answers.")
    ),
    request_body(
        description = "The content of the file. The limit is 64 MiB. The Content-Type header gives the media type.",
        content(("application/octet-stream"))
    ),
    responses(
        (status = 201, description = "The new message with the file. Its text is the file name. The server sends it with Said to the live connections that joined the channel.", body = ChatMessage),
        (status = 400, description = "The name is not valid, or the reply does not answer a message of the channel that is not a reply.", body = ApiError),
        (status = 404, description = "The channel does not exist for this user.", body = ApiError),
        (status = 413, description = "The file is larger than 64 MiB.")
    )
)]
async fn upload_chat_file(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Query(query): Query<FileQuery>,
    headers: HeaderMap,
    file: Bytes,
) -> Result<(StatusCode, Json<ChatMessage>), HttpError> {
    let organization = chat::channel_organization(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(&state, organization, signed.user_id, Action::UseChat).await?;
    if !chat::may_use(&state.database, id, signed.user_id).await? {
        return Err(HttpError::NotFound);
    }
    let media_type = chat_files::media_type(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
    );
    let upload = chat_files::Upload {
        channel: id,
        author: signed.user_id,
        name: &query.name,
        media_type,
        reply_to: query.reply_to,
    };
    let message = chat_files::share(&state.database, &state.library, upload, file).await?;
    state.hub.announce(message.clone()).await;
    Ok((StatusCode::CREATED, Json(message)))
}

#[utoipa::path(
    get,
    path = "/api/v1/chat-files/{id}",
    tag = "chat",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the file.")),
    responses(
        (status = 200, description = "The content of the file, with its media type and its name.", content_type = "application/octet-stream"),
        (status = 404, description = "The file does not exist for this user.", body = ApiError)
    )
)]
async fn download_chat_file(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, HttpError> {
    let (organization, channel, file) = chat::file(&state.database, id)
        .await?
        .ok_or(HttpError::NotFound)?;
    authorize(&state, organization, signed.user_id, Action::UseChat).await?;
    if !chat::may_use(&state.database, channel, signed.user_id).await? {
        return Err(HttpError::NotFound);
    }
    let bytes = chat_files::content(&state.library, &file).await?;
    Ok((
        [
            (header::CONTENT_TYPE, file.media_type.clone()),
            (
                header::CONTENT_DISPOSITION,
                chat_files::disposition(&file.name),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        ],
        bytes,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/direct-channels",
    tag = "chat",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = NewDirectChannel,
    responses(
        (status = 200, description = "The direct conversation with these members, which existed. Its name is the names of the other members.", body = Channel),
        (status = 201, description = "The new direct conversation. The server sends ChannelAdded to the live connections of each member.", body = Channel),
        (status = 400, description = "The conversation needs 1 to 8 other members of the organization.", body = ApiError),
        (status = 404, description = "The organization does not exist for this user.", body = ApiError)
    )
)]
async fn create_direct_channel(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewDirectChannel>,
) -> Result<(StatusCode, Json<Channel>), HttpError> {
    authorize(&state, id, signed.user_id, Action::UseChat).await?;
    let direct =
        chat::direct_channel(&state.database, id, signed.user_id, &request.members).await?;
    if !direct.created {
        return Ok((StatusCode::OK, Json(direct.channel)));
    }
    for member in &direct.members {
        match chat::channel_for(&state.database, direct.channel.id, *member).await {
            Ok(Some(channel)) => state.hub.add_channel(*member, channel).await,
            Ok(None) => {}
            Err(error) => {
                tracing::error!(%error, "The server cannot notify a member about a channel");
            }
        }
    }
    Ok((StatusCode::CREATED, Json(direct.channel)))
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
struct NumberQuery {
    #[serde(default)]
    pages: bool,
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/numbers/{number}",
    tag = "organizations",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("number" = i64, Path, description = "The number of a ticket, a task, or a page of the wiki, for example 12 for #12."),
        ("pages" = Option<bool>, Query, description = "With true, the answer can be a page of the wiki, and it names the places that mention the number. Older clients do not know them.")
    ),
    responses(
        (status = 200, description = "The ticket, the task, or the page with this number, and the places that mention it. The answer has only the places that the user sees.", body = Reference),
        (status = 404, description = "The organization or the number does not exist for this user.", body = ApiError)
    )
)]
async fn find_number(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, number)): Path<(Uuid, i64)>,
    Query(query): Query<NumberQuery>,
) -> Result<Json<Reference>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadProjects).await?;
    let rights = access::rights(&state.database, id, signed.user_id)
        .await
        .map_err(access::internal)?;
    let pages = query.pages && rights.is_some_and(|rights| allowed(&rights, Action::ReadWiki));
    references::find(&state.database, id, number, signed.user_id, pages)
        .await?
        .map(Json)
        .ok_or(HttpError::NotFound)
}

#[utoipa::path(
    get,
    path = "/api/v1/notifications",
    tag = "notifications",
    security(("bearer" = [])),
    params(
        ("chat" = Option<bool>, Query, description = "With true, the list also has the chat mentions. Older clients do not know them."),
        ("tasks" = Option<bool>, Query, description = "With true, the list also has the tasks that a person gave to the user. Older clients do not know them."),
        ("proofs" = Option<bool>, Query, description = "With true, the list also has the comments on the proofs of the user."),
        ("library" = Option<bool>, Query, description = "With true, the list also has the replies to annotations in the library."),
        ("permissions" = Option<bool>, Query, description = "With true, the list also has the requests for a permission and their answers. Older clients do not know them.")
    ),
    responses(
        (status = 200, description = "The newest 200 notifications of the user, the newest first.", body = [Notification])
    )
)]
async fn list_notifications(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Query(query): Query<InboxQuery>,
) -> Result<Json<Vec<Notification>>, HttpError> {
    let found = notifications::inbox(&state.database, signed.user_id, query)
        .await
        .map_err(TicketError::from)?;
    Ok(Json(found))
}

#[utoipa::path(
    post,
    path = "/api/v1/notifications/read",
    tag = "notifications",
    security(("bearer" = [])),
    request_body = ReadNotifications,
    responses(
        (status = 204, description = "The notifications are read."),
        (status = 400, description = "The request has more than 200 notifications.", body = ApiError)
    )
)]
async fn read_notifications(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Json(request): Json<ReadNotifications>,
) -> Result<StatusCode, HttpError> {
    if request.ids.len() > MAX_READ {
        return Err(HttpError::Invalid(
            "A request can mark 200 notifications or fewer.".to_owned(),
        ));
    }
    notifications::mark_read(&state.database, signed.user_id, &request.ids)
        .await
        .map_err(TicketError::from)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/invites/{token}/accept",
    tag = "organizations",
    params(("token" = String, Path, description = "The token of the invite link.")),
    request_body = AcceptInvite,
    responses(
        (status = 201, description = "The person is a member and has a session for this device.", body = Joined),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 401, description = "The person has an account, and the password is not correct (`wrong_credentials`). Or the account has two-factor sign-in and the request has no code (`code_required`) or a wrong code (`wrong_code`).", body = ApiError),
        (status = 410, description = "The link was used, expired, or does not exist.", body = ApiError),
        (status = 429, description = "Too many attempts failed. The Retry-After header gives the seconds to wait.", body = ApiError)
    )
)]
async fn accept_invite(
    State(state): State<AppState>,
    ClientAddress(address): ClientAddress,
    Path(token): Path<String>,
    Json(request): Json<AcceptInvite>,
) -> Result<(StatusCode, Json<Joined>), HttpError> {
    let email = links::invited(&state.database, &token).await?;
    let known = accounts::find_user(&state.database, &email).await?;
    let person = if known.is_some() {
        let code = request.code.as_deref();
        let user = sign_in_user(&state, address, &email, &request.password, code).await?;
        Joiner::Known(user)
    } else {
        Joiner::New {
            name: &request.name,
            password: &request.password,
        }
    };
    let accepted = links::accept_invite(&state.database, &token, person, &request.device).await?;
    tracing::info!(
        user = %accepted.user.id,
        organization = %accepted.organization_id,
        "Invite accepted"
    );
    note(
        &state,
        accepted.organization_id,
        Some(accepted.user.id),
        AuditAction::InviteAccepted,
        &accepted.user.name,
        accepted.role.as_str(),
    )
    .await;
    let joined = Joined {
        organization_id: accepted.organization_id,
        role: accepted.role,
        token: accepted.session_token,
        session: accepted.session,
        user_name: accepted.user.name,
    };
    Ok((StatusCode::CREATED, Json(joined)))
}

#[utoipa::path(
    post,
    path = "/api/v1/password-resets",
    tag = "sessions",
    request_body = ResetRequest,
    responses(
        (status = 202, description = "If the email address has an account, the server sends a reset token to it. The answer is the same for all addresses."),
        (status = 429, description = "Too many requests for this email address or network. The Retry-After header gives the seconds to wait.", body = ApiError),
        (status = 503, description = "The server cannot send email.", body = ApiError)
    )
)]
async fn request_password_reset(
    State(state): State<AppState>,
    ClientAddress(address): ClientAddress,
    Json(request): Json<ResetRequest>,
) -> Result<StatusCode, HttpError> {
    if state.mailer.is_none() {
        return Err(HttpError::MailOff);
    }
    state
        .reset_limits
        .start(&request.email, address, Instant::now())
        .map_err(HttpError::TooManyRequests)?
        .failed(Instant::now());
    match links::reset_for(&state.database, &request.email).await {
        Ok((token, user)) => {
            tracing::info!(user = %user.id, "Password reset asked");
            state.mail(
                reset_mail(&user.email, &token, state.public_url.as_deref()),
                "password reset",
            );
        }
        Err(links::LinkError::UnknownUser) => {
            tracing::info!("Password reset asked for an unknown email address");
        }
        Err(error) => return Err(error.into()),
    }
    Ok(StatusCode::ACCEPTED)
}

#[utoipa::path(
    post,
    path = "/api/v1/password-resets/{token}",
    tag = "sessions",
    params(("token" = String, Path, description = "The token of the password reset link.")),
    request_body = NewPassword,
    responses(
        (status = 204, description = "The password changed, and all sessions of the user ended."),
        (status = 400, description = "The password is not valid.", body = ApiError),
        (status = 410, description = "The link was used, expired, or does not exist.", body = ApiError)
    )
)]
async fn reset_password(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Json(request): Json<NewPassword>,
) -> Result<StatusCode, HttpError> {
    let user = links::reset_password(&state.database, &token, &request.password).await?;
    state.hub.close_user(user).await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/invites",
    tag = "organizations",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = NewInvite,
    responses(
        (status = 201, description = "The invite link. Send it to the person.", body = CreatedInvite),
        (status = 400, description = "The email address is not valid, or the organization does not have the role.", body = ApiError),
        (status = 401, description = "The request has no valid session.", body = ApiError),
        (status = 403, description = "Only administrators of the organization make invite links.", body = ApiError)
    )
)]
async fn create_invite(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<NewInvite>,
) -> Result<(StatusCode, Json<CreatedInvite>), HttpError> {
    authorize(&state, id, signed.user_id, Action::InvitePeople).await?;
    let (token, invite) = links::invite_to_role(
        &state.database,
        id,
        &request.email,
        request.role,
        request.role_id,
    )
    .await?;
    tracing::info!(organization = %id, invite = %invite.id, "Invite made");
    let role = admin::role_label(&state.database, invite.role, request.role_id).await?;
    note(
        &state,
        id,
        Some(signed.user_id),
        AuditAction::InviteMade,
        &invite.email,
        &role,
    )
    .await;
    let organization = links::organization_name(&state.database, id)
        .await?
        .unwrap_or_default();
    let emailed = state.mail(
        invite_mail(
            &invite.email,
            &organization,
            invite.role,
            &token,
            invite.expires_at,
            state.public_url.as_deref(),
        ),
        "invite",
    );
    let created = CreatedInvite {
        token,
        email: invite.email,
        role: invite.role,
        expires_at: invite.expires_at,
        emailed,
    };
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/invites",
    tag = "administration",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The invites that are not used and not expired, oldest first.", body = [PendingInvite]),
        (status = 403, description = "Only administrators see the invites.", body = ApiError)
    )
)]
async fn list_invites(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<PendingInvite>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    Ok(Json(admin::invites(&state.database, id).await?))
}

#[utoipa::path(
    delete,
    path = "/api/v1/organizations/{id}/invites/{invite}",
    tag = "administration",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("invite" = Uuid, Path, description = "The ID of the invite.")
    ),
    responses(
        (status = 204, description = "The invite link is not valid now."),
        (status = 403, description = "Only administrators revoke invites.", body = ApiError),
        (status = 404, description = "The organization has no such invite, or it was used.", body = ApiError)
    )
)]
async fn revoke_invite(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, invite)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    let Some(revoked) = admin::revoke_invite(&state.database, id, invite).await? else {
        return Err(HttpError::NotFound);
    };
    tracing::info!(organization = %id, invite = %invite, "Invite revoked");
    let role = admin::role_label(&state.database, revoked.role, revoked.role_id).await?;
    note(
        &state,
        id,
        Some(signed.user_id),
        AuditAction::InviteRevoked,
        &revoked.email,
        &role,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/memberships",
    tag = "administration",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The members with their email addresses and roles, in name order.", body = [OrganizationMember]),
        (status = 403, description = "Only administrators see the email addresses and the roles.", body = ApiError)
    )
)]
async fn list_memberships(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<OrganizationMember>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    Ok(Json(admin::members(&state.database, id).await?))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{id}/memberships/{user}",
    tag = "administration",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("user" = Uuid, Path, description = "The ID of the member.")
    ),
    request_body = RoleChange,
    responses(
        (status = 200, description = "The member with the new role. It applies at once, also to the live connections of the member.", body = OrganizationMember),
        (status = 400, description = "The organization does not have the role.", body = ApiError),
        (status = 403, description = "Only administrators change roles.", body = ApiError),
        (status = 404, description = "The person is not a member.", body = ApiError),
        (status = 409, description = "The member is the last administrator.", body = ApiError)
    )
)]
async fn change_membership(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, user)): Path<(Uuid, Uuid)>,
    Json(change): Json<RoleChange>,
) -> Result<Json<OrganizationMember>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    let member = admin::change_role(&state.database, id, user, change.role, change.role_id).await?;
    state.hub.recheck(&[user], id).await;
    tracing::info!(organization = %id, user = %user, role = change.role.as_str(), "Role changed");
    let role = admin::role_label(&state.database, member.role, member.role_id).await?;
    note(
        &state,
        id,
        Some(signed.user_id),
        AuditAction::RoleChanged,
        &member.name,
        &role,
    )
    .await;
    Ok(Json(member))
}

#[utoipa::path(
    delete,
    path = "/api/v1/organizations/{id}/memberships/{user}",
    tag = "administration",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("user" = Uuid, Path, description = "The ID of the member.")
    ),
    responses(
        (status = 204, description = "The person is not a member now. Their live connections close."),
        (status = 403, description = "Only administrators remove members.", body = ApiError),
        (status = 404, description = "The person is not a member.", body = ApiError),
        (status = 409, description = "The member is the last administrator.", body = ApiError)
    )
)]
async fn remove_membership(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, user)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    let removed = admin::remove_member(&state.database, id, user).await?;
    state.hub.close_user(user).await;
    tracing::info!(organization = %id, user = %user, "Member removed");
    note(
        &state,
        id,
        Some(signed.user_id),
        AuditAction::MemberRemoved,
        &removed.name,
        &removed.email,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/overview",
    tag = "administration",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The counts of the members, the invites, the projects, the documents, the open tickets, and the library of the organization.", body = OrganizationOverview),
        (status = 403, description = "Only administrators see the overview.", body = ApiError)
    )
)]
async fn organization_overview(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<OrganizationOverview>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    Ok(Json(admin::overview(&state.database, id).await?))
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each field is a parameter of the address"
)]
#[derive(Debug, Clone, Copy, Default, Deserialize)]
struct AuditQuery {
    #[serde(default)]
    permissions: bool,
    #[serde(default)]
    items: bool,
    #[serde(default)]
    roles: bool,
    #[serde(default)]
    wiki: bool,
    #[serde(default)]
    isbns: bool,
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/audit",    tag = "administration",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("permissions" = Option<bool>, Query, description = "With true, the list also has the requests for a permission and their answers. Older clients do not know them."),
        ("items" = Option<bool>, Query, description = "With true, the list also has the archived, deleted, and restored projects and packages. Older clients do not know them."),
        ("roles" = Option<bool>, Query, description = "With true, the list also has the changes of roles and of assigned projects. Older clients do not know them."),
        ("wiki" = Option<bool>, Query, description = "With true, the list also has the deleted and the restored pages of the wiki. Older clients do not know them."),
        ("isbns" = Option<bool>, Query, description = "With true, the list also has the changes of the ISBNs. Older clients do not know them.")
    ),
    responses(
        (status = 200, description = "The last 200 administration events of the organization, newest first.", body = [AuditEvent]),
        (status = 403, description = "Only administrators see the audit log.", body = ApiError)
    )
)]
async fn list_audit(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Query(query): Query<AuditQuery>,
) -> Result<Json<Vec<AuditEvent>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    let mut events = audit::events(&state.database, id)
        .await
        .map_err(|error| HttpError::Internal(error.to_string()))?;
    events.retain(|event| {
        (query.permissions || !event.action.is_about_permission())
            && (query.items || !event.action.is_about_item())
            && (query.roles || !event.action.is_about_role())
            && (query.wiki || !event.action.is_about_wiki())
            && (query.isbns || !event.action.is_about_isbn())
    });
    Ok(Json(events))
}

pub(crate) async fn note(
    state: &AppState,
    organization: Uuid,
    actor: Option<Uuid>,
    action: AuditAction,
    subject: &str,
    detail: &str,
) {
    if let Err(error) = audit::record(
        &state.database,
        organization,
        actor,
        action,
        subject,
        detail,
    )
    .await
    {
        tracing::error!(%error, action = action.as_str(), "The server cannot store an audit event");
    }
}

async fn require_server_admin(state: &AppState, user_id: Uuid) -> Result<(), HttpError> {
    let allowed = server_admin::is_server_admin(&state.database, user_id)
        .await
        .map_err(|error| HttpError::Internal(error.to_string()))?;
    if allowed {
        Ok(())
    } else {
        Err(HttpError::Forbidden)
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/me",
    tag = "sessions",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The user of the session: the ID, the name, the email address, and the server role.", body = Me),
        (status = 401, description = "The request has no valid session.", body = ApiError)
    )
)]
async fn get_me(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<Me>, HttpError> {
    Ok(Json(
        server_admin::me(&state.database, signed.user_id).await?,
    ))
}

#[utoipa::path(
    patch,
    path = "/api/v1/me",
    tag = "sessions",
    security(("bearer" = [])),
    request_body = MeChange,
    responses(
        (status = 200, description = "The settings changed. The answer is the user with the new settings.", body = Me),
        (status = 401, description = "The request has no valid session.", body = ApiError)
    )
)]
async fn change_me(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Json(change): Json<MeChange>,
) -> Result<Json<Me>, HttpError> {
    Ok(Json(
        server_admin::change_me(&state.database, signed.user_id, &change).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/server/overview",
    tag = "server",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The version, the start time, the counts, the jobs, and the backups of the server.", body = ServerOverview),
        (status = 403, description = "Only server administrators see the server.", body = ApiError)
    )
)]
async fn server_overview(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<ServerOverview>, HttpError> {
    require_server_admin(&state, signed.user_id).await?;
    let overview =
        server_admin::overview(&state.database, state.started_at, state.backups.as_ref()).await?;
    Ok(Json(overview))
}

#[utoipa::path(
    get,
    path = "/api/v1/server/organizations",
    tag = "server",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "All organizations of the server in name order, with their counts.", body = [ServerOrganization]),
        (status = 403, description = "Only server administrators see all organizations.", body = ApiError)
    )
)]
async fn server_organizations(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<Vec<ServerOrganization>>, HttpError> {
    require_server_admin(&state, signed.user_id).await?;
    Ok(Json(server_admin::organizations(&state.database).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/server/organizations",
    tag = "server",
    security(("bearer" = [])),
    request_body = NewOrganization,
    responses(
        (status = 201, description = "The new organization and the invite of its first administrator.", body = CreatedOrganization),
        (status = 400, description = "The name or the email address is not valid.", body = ApiError),
        (status = 403, description = "Only server administrators make organizations.", body = ApiError)
    )
)]
async fn create_server_organization(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Json(request): Json<NewOrganization>,
) -> Result<(StatusCode, Json<CreatedOrganization>), HttpError> {
    require_server_admin(&state, signed.user_id).await?;
    let mut created =
        server_admin::create_organization(&state.database, signed.user_id, &request).await?;
    tracing::info!(organization = %created.id, "Organization made");
    created.invite.emailed = state.mail(
        invite_mail(
            &created.invite.email,
            &created.name,
            created.invite.role,
            &created.invite.token,
            created.invite.expires_at,
            state.public_url.as_deref(),
        ),
        "invite",
    );
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    get,
    path = "/api/v1/server/users",
    tag = "server",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The users of the server in name order, 1000 or fewer.", body = [ServerUser]),
        (status = 403, description = "Only server administrators see all users.", body = ApiError)
    )
)]
async fn server_users(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<Vec<ServerUser>>, HttpError> {
    require_server_admin(&state, signed.user_id).await?;
    Ok(Json(server_admin::users(&state.database).await?))
}

#[utoipa::path(
    patch,
    path = "/api/v1/server/users/{id}",
    tag = "server",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the user.")),
    request_body = ServerRoleChange,
    responses(
        (status = 200, description = "The user with the new server role.", body = ServerUser),
        (status = 403, description = "Only server administrators change the server role.", body = ApiError),
        (status = 404, description = "The user does not exist.", body = ApiError),
        (status = 409, description = "The user is the last server administrator.", body = ApiError)
    )
)]
async fn change_server_role(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(change): Json<ServerRoleChange>,
) -> Result<Json<ServerUser>, HttpError> {
    require_server_admin(&state, signed.user_id).await?;
    let user = server_admin::set_role(&state.database, id, change.server_admin).await?;
    tracing::info!(user = %id, server_admin = change.server_admin, "Server role changed");
    Ok(Json(user))
}

#[utoipa::path(
    post,
    path = "/api/v1/server/users/{id}/password-reset",
    tag = "server",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the user.")),
    responses(
        (status = 201, description = "A password reset token for the user, valid for 24 hours and one use.", body = ResetLink),
        (status = 403, description = "Only server administrators make reset tokens, and only with a session.", body = ApiError),
        (status = 404, description = "The user does not exist.", body = ApiError)
    )
)]
async fn create_reset_link(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ResetLink>), HttpError> {
    session_only(&signed)?;
    require_server_admin(&state, signed.user_id).await?;
    let mut link = server_admin::reset_link(&state.database, id).await?;
    tracing::info!(user = %id, "Password reset made");
    link.emailed = state.mail(
        reset_mail(&link.email, &link.token, state.public_url.as_deref()),
        "password reset",
    );
    Ok((StatusCode::CREATED, Json(link)))
}

#[utoipa::path(
    get,
    path = "/api/v1/server/jobs",
    tag = "server",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The last 200 failed jobs, newest first.", body = [FailedJob]),
        (status = 403, description = "Only server administrators see the jobs.", body = ApiError)
    )
)]
async fn server_jobs(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<Vec<FailedJob>>, HttpError> {
    require_server_admin(&state, signed.user_id).await?;
    Ok(Json(server_admin::failed_jobs(&state.database).await?))
}

/// Examines the password and the code of a user, with the limits for failed sign-ins.
async fn sign_in_user(
    state: &AppState,
    address: Option<IpAddr>,
    email: &str,
    password: &str,
    code: Option<&str>,
) -> Result<User, HttpError> {
    let attempt = state
        .limits
        .start(email, address, Instant::now())
        .map_err(HttpError::TooManyAttempts)?;
    let user = match accounts::authenticate(&state.database, email, password).await {
        Ok(user) => user,
        Err(AccountError::WrongCredentials) => {
            attempt.failed(Instant::now());
            return Err(HttpError::WrongCredentials);
        }
        Err(error) => return Err(error.into()),
    };
    if two_factor::enabled(&state.database, user.id).await? {
        let Some(code) = code else {
            return Err(HttpError::CodeRequired);
        };
        if !two_factor::verify(&state.database, user.id, code, jiff::Timestamp::now()).await? {
            attempt.failed(Instant::now());
            return Err(HttpError::WrongCode);
        }
    }
    attempt.succeeded();
    Ok(user)
}

#[utoipa::path(
    post,
    path = "/api/v1/sessions",
    tag = "sessions",
    request_body = SignIn,
    responses(
        (status = 201, description = "The sign-in made a session for this device.", body = SignedIn),
        (status = 400, description = "The request is not valid.", body = ApiError),
        (status = 401, description = "The email address or the password is not correct (`wrong_credentials`). Or the user has two-factor sign-in and the request has no code (`code_required`) or a wrong code (`wrong_code`).", body = ApiError),
        (status = 429, description = "Too many sign-ins failed. The Retry-After header gives the seconds to wait.", body = ApiError)
    )
)]
async fn sign_in(
    State(state): State<AppState>,
    ClientAddress(address): ClientAddress,
    Json(request): Json<SignIn>,
) -> Result<(StatusCode, Json<SignedIn>), HttpError> {
    let user = sign_in_user(
        &state,
        address,
        &request.email,
        &request.password,
        request.code.as_deref(),
    )
    .await?;
    let (token, session) = sessions::start(&state.database, user.id, &request.device).await?;
    tracing::info!(user = %user.id, session = %session.id, "Signed in");
    Ok((
        StatusCode::CREATED,
        Json(SignedIn {
            token,
            session,
            user_name: user.name,
        }),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/access-tokens",
    tag = "access tokens",
    security(("bearer" = [])),
    request_body = NewAccessToken,
    responses(
        (status = 201, description = "The new token. Only this answer contains the token.", body = CreatedAccessToken),
        (status = 400, description = "The name or the expiry time is not valid.", body = ApiError),
        (status = 401, description = "The request has no valid session.", body = ApiError),
        (status = 403, description = "Only a session can make an access token.", body = ApiError),
        (status = 409, description = "The user has 100 access tokens.", body = ApiError)
    )
)]
async fn create_access_token(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Json(request): Json<NewAccessToken>,
) -> Result<(StatusCode, Json<CreatedAccessToken>), HttpError> {
    if signed.session_id.is_none() {
        return Err(HttpError::Forbidden);
    }
    let (token, access_token) = access_tokens::create(
        &state.database,
        signed.user_id,
        &request.name,
        request.expires_at,
    )
    .await?;
    tracing::info!(user = %signed.user_id, token = %access_token.id, "Access token made");
    Ok((
        StatusCode::CREATED,
        Json(CreatedAccessToken {
            token,
            access_token,
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/access-tokens",
    tag = "access tokens",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The access tokens of the user, without the tokens.", body = [AccessToken]),
        (status = 401, description = "The request has no valid session.", body = ApiError)
    )
)]
async fn list_access_tokens(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<Vec<AccessToken>>, HttpError> {
    Ok(Json(
        access_tokens::list(&state.database, signed.user_id).await?,
    ))
}

#[utoipa::path(
    delete,
    path = "/api/v1/access-tokens/{id}",
    tag = "access tokens",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the access token.")),
    responses(
        (status = 204, description = "The access token is revoked."),
        (status = 401, description = "The request has no valid session.", body = ApiError),
        (status = 404, description = "The user has no access token with this ID.", body = ApiError)
    )
)]
async fn revoke_access_token(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    if access_tokens::revoke(&state.database, signed.user_id, id).await? {
        // The connections of other tokens start again.
        state
            .hub
            .close_connections(signed.user_id, |session| session.is_none())
            .await;
        tracing::info!(user = %signed.user_id, token = %id, "Access token revoked");
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(HttpError::NotFound)
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/sessions",
    tag = "sessions",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The sessions of the user.", body = [Session]),
        (status = 401, description = "The request has no valid session.", body = ApiError)
    )
)]
async fn list_sessions(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<Vec<Session>>, HttpError> {
    let sessions = sessions::list(&state.database, signed.user_id, signed.session_id).await?;
    Ok(Json(sessions))
}

#[utoipa::path(
    delete,
    path = "/api/v1/sessions/{id}",
    tag = "sessions",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the session.")),
    responses(
        (status = 204, description = "The session ended."),
        (status = 401, description = "The request has no valid session.", body = ApiError),
        (status = 404, description = "The user has no session with this ID.", body = ApiError)
    )
)]
async fn end_session(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, HttpError> {
    if sessions::end(&state.database, signed.user_id, id).await? {
        state
            .hub
            .close_connections(signed.user_id, |session| session == Some(id))
            .await;
        tracing::info!(user = %signed.user_id, session = %id, "Session ended");
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(HttpError::NotFound)
    }
}

fn session_only(signed: &sessions::Identity) -> Result<(), HttpError> {
    if signed.session_id.is_none() {
        return Err(HttpError::Forbidden);
    }
    Ok(())
}

#[utoipa::path(
    post,
    path = "/api/v1/me/two-factor/setup",
    tag = "sessions",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "A new secret for an authenticator app. Two-factor sign-in starts only after the user sends a code for it.", body = TwoFactorSetup),
        (status = 403, description = "Only a session can change two-factor sign-in.", body = ApiError),
        (status = 409, description = "Two-factor sign-in is already on.", body = ApiError)
    )
)]
async fn start_two_factor(
    State(state): State<AppState>,
    Caller(signed): Caller,
) -> Result<Json<TwoFactorSetup>, HttpError> {
    session_only(&signed)?;
    let email = accounts::user_email(&state.database, signed.user_id)
        .await?
        .ok_or(HttpError::Unauthenticated)?;
    if two_factor::enabled(&state.database, signed.user_id).await? {
        return Err(HttpError::Conflict(
            "Two-factor sign-in is already on.".to_owned(),
        ));
    }
    let setup = two_factor::start(&state.database, signed.user_id, &email).await?;
    Ok(Json(TwoFactorSetup {
        secret: setup.secret,
        uri: setup.uri,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/me/two-factor",
    tag = "sessions",
    security(("bearer" = [])),
    request_body = TwoFactorCode,
    responses(
        (status = 200, description = "Two-factor sign-in is on. Only this answer contains the 10 recovery codes.", body = RecoveryCodes),
        (status = 400, description = "The setup did not start, or the code is not correct.", body = ApiError),
        (status = 403, description = "Only a session can change two-factor sign-in.", body = ApiError),
        (status = 429, description = "Too many attempts failed. The Retry-After header gives the seconds to wait.", body = ApiError)
    )
)]
async fn confirm_two_factor(
    State(state): State<AppState>,
    ClientAddress(address): ClientAddress,
    Caller(signed): Caller,
    Json(request): Json<TwoFactorCode>,
) -> Result<Json<RecoveryCodes>, HttpError> {
    session_only(&signed)?;
    let email = accounts::user_email(&state.database, signed.user_id)
        .await?
        .ok_or(HttpError::Unauthenticated)?;
    let attempt = state
        .limits
        .start(&email, address, Instant::now())
        .map_err(HttpError::TooManyAttempts)?;
    match two_factor::confirm(
        &state.database,
        signed.user_id,
        &request.code,
        jiff::Timestamp::now(),
    )
    .await
    {
        Ok(codes) => {
            attempt.succeeded();
            tracing::info!(user = %signed.user_id, "Two-factor sign-in turned on");
            Ok(Json(RecoveryCodes { codes }))
        }
        Err(error @ two_factor::TwoFactorError::WrongCode) => {
            attempt.failed(Instant::now());
            Err(error.into())
        }
        Err(error) => Err(error.into()),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/me/two-factor/off",
    tag = "sessions",
    security(("bearer" = [])),
    request_body = TwoFactorCode,
    responses(
        (status = 204, description = "Two-factor sign-in is off. The recovery codes are deleted."),
        (status = 400, description = "The code is not correct.", body = ApiError),
        (status = 403, description = "Only a session can change two-factor sign-in.", body = ApiError),
        (status = 429, description = "Too many attempts failed. The Retry-After header gives the seconds to wait.", body = ApiError)
    )
)]
async fn turn_off_two_factor(
    State(state): State<AppState>,
    ClientAddress(address): ClientAddress,
    Caller(signed): Caller,
    Json(request): Json<TwoFactorCode>,
) -> Result<StatusCode, HttpError> {
    session_only(&signed)?;
    let email = accounts::user_email(&state.database, signed.user_id)
        .await?
        .ok_or(HttpError::Unauthenticated)?;
    let attempt = state
        .limits
        .start(&email, address, Instant::now())
        .map_err(HttpError::TooManyAttempts)?;
    let now = jiff::Timestamp::now();
    if !two_factor::verify(&state.database, signed.user_id, &request.code, now).await? {
        attempt.failed(Instant::now());
        return Err(two_factor::TwoFactorError::WrongCode.into());
    }
    attempt.succeeded();
    two_factor::turn_off(&state.database, signed.user_id).await?;
    tracing::info!(user = %signed.user_id, "Two-factor sign-in turned off");
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/me/password",
    tag = "sessions",
    security(("bearer" = [])),
    request_body = PasswordChange,
    responses(
        (status = 204, description = "The password changed. The other sessions of the user ended, and the access tokens are revoked."),
        (status = 400, description = "The new password is not valid.", body = ApiError),
        (status = 401, description = "The current password is not correct, or the request has no valid session.", body = ApiError),
        (status = 403, description = "Only a session can change the password.", body = ApiError),
        (status = 429, description = "Too many attempts failed. The Retry-After header gives the seconds to wait.", body = ApiError)
    )
)]
async fn change_password(
    State(state): State<AppState>,
    ClientAddress(address): ClientAddress,
    Caller(signed): Caller,
    Json(request): Json<PasswordChange>,
) -> Result<StatusCode, HttpError> {
    let Some(session) = signed.session_id else {
        return Err(HttpError::Forbidden);
    };
    let email = accounts::user_email(&state.database, signed.user_id)
        .await?
        .ok_or(HttpError::Unauthenticated)?;
    let attempt = state
        .limits
        .start(&email, address, Instant::now())
        .map_err(HttpError::TooManyAttempts)?;
    match accounts::change_password(
        &state.database,
        signed.user_id,
        session,
        &request.current_password,
        &request.password,
    )
    .await
    {
        Ok(()) => attempt.succeeded(),
        Err(AccountError::WrongCredentials) => {
            attempt.failed(Instant::now());
            return Err(HttpError::WrongCredentials);
        }
        Err(error) => return Err(error.into()),
    }
    state
        .hub
        .close_connections(signed.user_id, |kept| kept != Some(session))
        .await;
    tracing::info!(user = %signed.user_id, "Password changed");
    Ok(StatusCode::NO_CONTENT)
}

fn health(status: Status) -> Json<Health> {
    Json(Health {
        status,
        version: VERSION.to_owned(),
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/health/ready",
    tag = "health",
    responses(
        (status = 200, description = "The server can use its database.", body = Health),
        (status = 503, description = "The server cannot use its database.", body = Health)
    )
)]
async fn ready(State(state): State<AppState>) -> (StatusCode, Json<Health>) {
    if database::is_ready(&state.database).await {
        (StatusCode::OK, health(Status::Ok))
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, health(Status::Unavailable))
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/health/live",
    tag = "health",
    responses((status = 200, description = "The server process runs.", body = Health))
)]
async fn live() -> Json<Health> {
    health(Status::Ok)
}

async fn openapi() -> Json<utoipa::openapi::OpenApi> {
    Json(Description::openapi())
}

#[cfg(test)]
pub(crate) mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;
    use crate::database::unreachable;
    use crate::mail::tests::Outbox;
    use crate::testing::test_database;

    async fn get(path: &str) -> (StatusCode, Value) {
        get_from(router(state(unreachable())), path).await
    }

    async fn get_from(router: Router, path: &str) -> (StatusCode, Value) {
        let response = router
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn the_live_check_answers_with_the_version() {
        let (status, body) = get("/api/v1/health/live").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") })
        );
    }

    #[tokio::test]
    async fn the_openapi_description_contains_each_route() {
        let (status, body) = get("/api/v1/openapi.json").await;

        assert_eq!(status, StatusCode::OK);
        assert!(body["openapi"].as_str().unwrap().starts_with("3."));
        assert!(body["paths"]["/api/v1/health/live"]["get"].is_object());
    }

    #[tokio::test]
    async fn the_ready_check_fails_while_the_database_is_unreachable() {
        let (status, body) = get("/api/v1/health/ready").await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["status"], "unavailable");
    }

    #[tokio::test]
    async fn the_ready_check_passes_with_a_database() {
        let Some(database) = test_database().await else {
            return;
        };

        let (status, body) =
            get_from(router(state(database.pool.clone())), "/api/v1/health/ready").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "ok");
    }

    #[tokio::test]
    async fn the_openapi_description_contains_the_ready_check() {
        let (_, body) = get("/api/v1/openapi.json").await;

        assert!(body["paths"]["/api/v1/health/ready"]["get"].is_object());
    }

    pub(crate) const PASSWORD: &str = "correct horse battery";

    pub(crate) async fn send(
        router: Router,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(path);
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let request = match body {
            Some(body) => request
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
            None => request.body(Body::empty()).unwrap(),
        };
        let response = router.oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    fn state(pool: PgPool) -> AppState {
        AppState::new(pool, Library::in_memory().unwrap())
    }

    pub(crate) fn app(pool: &PgPool) -> Router {
        router(state(pool.clone()))
    }

    async fn sign_in_ann(pool: &PgPool) -> Value {
        crate::accounts::create_user(pool, "ann@example.com", "Ann", PASSWORD)
            .await
            .unwrap();
        let (status, body) = send(
            app(pool),
            "POST",
            "/api/v1/sessions",
            None,
            Some(json!({ "email": "ann@example.com", "password": PASSWORD, "device": "Laptop" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        body
    }

    #[tokio::test]
    async fn a_request_without_a_token_is_unauthenticated() {
        let (status, body) = send(
            router(state(unreachable())),
            "GET",
            "/api/v1/sessions",
            None,
            None,
        )
        .await;

        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["code"], "unauthenticated");
    }

    #[tokio::test]
    async fn sign_in_gives_a_token_for_the_right_password() {
        let Some(database) = test_database().await else {
            return;
        };

        let body = sign_in_ann(&database.pool).await;

        assert!(body["token"].as_str().unwrap().starts_with("pws_"));
        assert_eq!(body["session"]["device"], "Laptop");
        assert_eq!(body["session"]["current"], true);
        assert_eq!(body["user_name"], "Ann");
    }

    #[tokio::test]
    async fn sign_in_with_a_wrong_password_is_refused() {
        let Some(database) = test_database().await else {
            return;
        };
        sign_in_ann(&database.pool).await;

        let (status, body) = send(
            app(&database.pool),
            "POST",
            "/api/v1/sessions",
            None,
            Some(json!({ "email": "ann@example.com", "password": "a wrong password", "device": "Phone" })),
        )
        .await;

        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["code"], "wrong_credentials");
    }

    fn sign_in_request(password: &str, forwarded: Option<&str>) -> Request<Body> {
        let mut request =
            Request::post("/api/v1/sessions").header("content-type", "application/json");
        if let Some(forwarded) = forwarded {
            request = request.header("x-forwarded-for", forwarded);
        }
        let body = json!({ "email": "ann@example.com", "password": password, "device": "Phone" });
        request.body(Body::from(body.to_string())).unwrap()
    }

    fn fail_from(state: &AppState, email: &str, address: Option<&str>, times: usize) {
        let now = std::time::Instant::now();
        let address = address.map(|address| address.parse().unwrap());
        for _ in 0..times {
            state.limits.start(email, address, now).unwrap().failed(now);
        }
    }

    #[tokio::test]
    async fn a_sign_in_after_too_many_failures_tells_the_time_to_wait() {
        let state = state(unreachable());
        fail_from(&state, "ann@example.com", None, 5);

        let response = router(state)
            .oneshot(sign_in_request(PASSWORD, None))
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(response.headers()["retry-after"], "900");
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["code"], "too_many_attempts");
        assert_eq!(
            body["message"],
            "Too many sign-ins failed. Try again in 15 minutes."
        );
    }

    #[tokio::test]
    async fn behind_a_trusted_proxy_the_forwarded_address_counts() {
        let trusting = state(unreachable()).with_trust_forwarded(true);
        let direct = state(unreachable());
        for state in [&trusting, &direct] {
            for index in 0..20 {
                let email = format!("user{index}@example.com");
                fail_from(state, &email, Some("203.0.113.9"), 1);
            }
        }

        let response = router(trusting)
            .oneshot(sign_in_request(PASSWORD, Some("203.0.113.9")))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);

        let response = router(direct)
            .oneshot(sign_in_request(PASSWORD, Some("203.0.113.9")))
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn the_openapi_description_contains_the_access_tokens() {
        let (_, body) = get("/api/v1/openapi.json").await;

        assert!(body["paths"]["/api/v1/access-tokens"]["post"].is_object());
        assert!(body["paths"]["/api/v1/access-tokens/{id}"]["delete"].is_object());
    }

    #[tokio::test]
    async fn an_access_token_has_the_rights_of_its_user_until_it_is_revoked() {
        let Some(database) = test_database().await else {
            return;
        };
        let signed_in = sign_in_ann(&database.pool).await;
        let session = signed_in["token"].as_str().unwrap();
        let app = app(&database.pool);

        let (status, created) = send(
            app.clone(),
            "POST",
            "/api/v1/access-tokens",
            Some(session),
            Some(json!({ "name": "CI" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let token = created["token"].as_str().unwrap();
        assert!(token.starts_with("pwt_"));
        assert_eq!(created["access_token"]["name"], "CI");

        let (status, _) = send(
            app.clone(),
            "GET",
            "/api/v1/organizations",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (_, sessions) = send(app.clone(), "GET", "/api/v1/sessions", Some(token), None).await;
        assert_eq!(sessions[0]["current"], false);
        let (status, _) = send(
            app.clone(),
            "POST",
            "/api/v1/access-tokens",
            Some(token),
            Some(json!({ "name": "More" })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (_, tokens) = send(
            app.clone(),
            "GET",
            "/api/v1/access-tokens",
            Some(session),
            None,
        )
        .await;
        assert_eq!(tokens.as_array().unwrap().len(), 1);
        assert!(tokens[0].get("token").is_none());
        assert!(tokens[0]["last_used_at"].is_string());

        let id = created["access_token"]["id"].as_str().unwrap();
        let path = format!("/api/v1/access-tokens/{id}");
        let (status, _) = send(app.clone(), "DELETE", &path, Some(session), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(
            app.clone(),
            "GET",
            "/api/v1/organizations",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _) = send(app, "DELETE", &path, Some(session), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn an_access_token_needs_a_name_and_a_future_expiry() {
        let Some(database) = test_database().await else {
            return;
        };
        let signed_in = sign_in_ann(&database.pool).await;
        let session = signed_in["token"].as_str().unwrap();

        for request in [
            json!({ "name": "  " }),
            json!({ "name": "CI", "expires_at": "2020-01-01T00:00:00Z" }),
        ] {
            let (status, body) = send(
                app(&database.pool),
                "POST",
                "/api/v1/access-tokens",
                Some(session),
                Some(request),
            )
            .await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
            assert_eq!(body["code"], "invalid_request");
        }
    }

    #[tokio::test]
    async fn five_wrong_passwords_refuse_the_sign_in_for_a_time() {
        let Some(database) = test_database().await else {
            return;
        };
        crate::accounts::create_user(&database.pool, "ann@example.com", "Ann", PASSWORD)
            .await
            .unwrap();
        let app = app(&database.pool);
        for _ in 0..5 {
            let response = app
                .clone()
                .oneshot(sign_in_request("a wrong password", None))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }

        let response = app.oneshot(sign_in_request(PASSWORD, None)).await.unwrap();

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn the_sessions_show_the_current_device_and_sign_out_ends_one() {
        let Some(database) = test_database().await else {
            return;
        };
        let signed_in = sign_in_ann(&database.pool).await;
        let token = signed_in["token"].as_str().unwrap();
        let id = signed_in["session"]["id"].as_str().unwrap();

        let (status, sessions) = send(
            app(&database.pool),
            "GET",
            "/api/v1/sessions",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(sessions[0]["device"], "Laptop");
        assert_eq!(sessions[0]["current"], true);

        let (status, _) = send(
            app(&database.pool),
            "DELETE",
            &format!("/api/v1/sessions/{id}"),
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);

        let (status, _) = send(
            app(&database.pool),
            "GET",
            "/api/v1/sessions",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn the_openapi_description_contains_the_sessions_and_the_bearer_scheme() {
        let (_, body) = get("/api/v1/openapi.json").await;

        assert!(body["paths"]["/api/v1/sessions"]["post"].is_object());
        assert!(body["paths"]["/api/v1/sessions"]["get"].is_object());
        assert!(body["paths"]["/api/v1/sessions/{id}"]["delete"].is_object());
        assert_eq!(
            body["components"]["securitySchemes"]["bearer"]["scheme"],
            "bearer"
        );
    }

    async fn press_with_invite(pool: &PgPool, role: Role) -> (Uuid, String) {
        let organization = crate::links::create_organization(pool, "Field Press")
            .await
            .unwrap();
        let (token, _) = crate::links::invite(pool, organization.id, "bob@example.com", role)
            .await
            .unwrap();
        (organization.id, token)
    }

    async fn accept(pool: &PgPool, token: &str) -> (StatusCode, Value) {
        send(
            app(pool),
            "POST",
            &format!("/api/v1/invites/{token}/accept"),
            None,
            Some(json!({ "name": "Bob", "password": PASSWORD, "device": "Laptop" })),
        )
        .await
    }

    fn acceptance(token: &str, password: &str, code: Option<&str>) -> Request<Body> {
        let body = json!({
            "name": "Ann",
            "password": password,
            "device": "Phone",
            "code": code
        });
        Request::post(format!("/api/v1/invites/{token}/accept"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    async fn invite_for_ann(pool: &PgPool) -> String {
        let press = crate::links::create_organization(pool, "Field Press")
            .await
            .unwrap();
        let (token, _) = crate::links::invite(pool, press.id, "ann@example.com", Role::Member)
            .await
            .unwrap();
        token
    }

    #[tokio::test]
    async fn an_invite_counts_wrong_passwords_as_the_sign_in_does() {
        let Some(database) = test_database().await else {
            return;
        };
        sign_in_ann(&database.pool).await;
        let token = invite_for_ann(&database.pool).await;
        let router = app(&database.pool);
        let mut answers = Vec::new();

        for _ in 0..6 {
            let request = acceptance(&token, "a wrong password", None);
            answers.push(router.clone().oneshot(request).await.unwrap().status());
        }

        assert_eq!(answers[..5], [StatusCode::UNAUTHORIZED; 5]);
        assert_eq!(answers[5], StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn an_invite_asks_for_the_code_of_the_two_factor_sign_in() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let signed = sign_in_ann(pool).await;
        let (_, codes) = two_factor_on(pool, signed["token"].as_str().unwrap()).await;
        let token = invite_for_ann(pool).await;
        let answer = async |code: Option<&str>| {
            let request = acceptance(&token, PASSWORD, code);
            let response = app(pool).oneshot(request).await.unwrap();
            let status = response.status();
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            let body: Value = serde_json::from_slice(&bytes).unwrap();
            (status, body["code"].clone())
        };

        assert_eq!(
            answer(None).await,
            (StatusCode::UNAUTHORIZED, json!("code_required"))
        );
        assert_eq!(
            answer(Some("zzzzz-zzzzz")).await,
            (StatusCode::UNAUTHORIZED, json!("wrong_code"))
        );
        assert_eq!(answer(Some(&codes[0])).await.0, StatusCode::CREATED);
    }

    #[tokio::test]
    async fn an_invite_link_signs_in_the_new_member() {
        let Some(database) = test_database().await else {
            return;
        };
        let (organization, token) = press_with_invite(&database.pool, Role::Member).await;

        let (status, body) = accept(&database.pool, &token).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(body["organization_id"], organization.to_string());
        assert_eq!(body["role"], "member");
        assert_eq!(body["user_name"], "Bob");
        assert!(body["token"].as_str().unwrap().starts_with("pws_"));
    }

    #[tokio::test]
    async fn a_used_invite_link_is_gone() {
        let Some(database) = test_database().await else {
            return;
        };
        let (_, token) = press_with_invite(&database.pool, Role::Member).await;
        accept(&database.pool, &token).await;

        let (status, body) = accept(&database.pool, &token).await;

        assert_eq!(status, StatusCode::GONE);
        assert_eq!(body["code"], "link_not_valid");
    }

    #[tokio::test]
    async fn administrators_make_invite_links_and_members_cannot() {
        let Some(database) = test_database().await else {
            return;
        };
        let (organization, token) = press_with_invite(&database.pool, Role::Administrator).await;
        let (_, administrator) = accept(&database.pool, &token).await;
        let (member_token, _) =
            crate::links::invite(&database.pool, organization, "cy@example.com", Role::Member)
                .await
                .unwrap();
        let (_, member) = send(
            app(&database.pool),
            "POST",
            &format!("/api/v1/invites/{member_token}/accept"),
            None,
            Some(json!({ "name": "Cy", "password": PASSWORD, "device": "Phone" })),
        )
        .await;
        let path = format!("/api/v1/organizations/{organization}/invites");
        let request = json!({ "email": "dee@example.com", "role": "member" });

        let (status, invite) = send(
            app(&database.pool),
            "POST",
            &path,
            administrator["token"].as_str(),
            Some(request.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert!(invite["token"].as_str().unwrap().starts_with("pwi_"));
        assert_eq!(invite["email"], "dee@example.com");

        let (status, body) = send(
            app(&database.pool),
            "POST",
            &path,
            member["token"].as_str(),
            Some(request),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");
    }

    #[tokio::test]
    async fn a_reset_link_sets_a_new_password() {
        let Some(database) = test_database().await else {
            return;
        };
        sign_in_ann(&database.pool).await;
        let token = crate::links::reset_link(&database.pool, "ann@example.com")
            .await
            .unwrap();
        let new_password = "a brand new password";

        let (status, _) = send(
            app(&database.pool),
            "POST",
            &format!("/api/v1/password-resets/{token}"),
            None,
            Some(json!({ "password": new_password })),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);

        let (status, _) = send(
            app(&database.pool),
            "POST",
            "/api/v1/sessions",
            None,
            Some(
                json!({ "email": "ann@example.com", "password": new_password, "device": "Laptop" }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    #[tokio::test]
    async fn a_new_password_keeps_only_the_session_that_changed_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let laptop = sign_in_ann(pool).await["token"]
            .as_str()
            .unwrap()
            .to_owned();
        let (_, phone) = send(
            app(pool),
            "POST",
            "/api/v1/sessions",
            None,
            Some(json!({ "email": "ann@example.com", "password": PASSWORD, "device": "Phone" })),
        )
        .await;
        let phone = phone["token"].as_str().unwrap().to_owned();
        let (_, created) = send(
            app(pool),
            "POST",
            "/api/v1/access-tokens",
            Some(&laptop),
            Some(json!({ "name": "CI" })),
        )
        .await;
        let ci = created["token"].as_str().unwrap().to_owned();
        let new_password = "a brand new password";
        let change = |current: &str, password: &str| {
            Some(json!({ "current_password": current, "password": password }))
        };

        let (wrong, body) = send(
            app(pool),
            "POST",
            "/api/v1/me/password",
            Some(&laptop),
            change("not the password", new_password),
        )
        .await;
        assert_eq!(wrong, StatusCode::UNAUTHORIZED);
        assert_eq!(body["code"], "wrong_credentials");
        let (short, _) = send(
            app(pool),
            "POST",
            "/api/v1/me/password",
            Some(&laptop),
            change(PASSWORD, "short"),
        )
        .await;
        assert_eq!(short, StatusCode::BAD_REQUEST);
        let (with_token, _) = send(
            app(pool),
            "POST",
            "/api/v1/me/password",
            Some(&ci),
            change(PASSWORD, new_password),
        )
        .await;
        assert_eq!(with_token, StatusCode::FORBIDDEN);

        let (changed, _) = send(
            app(pool),
            "POST",
            "/api/v1/me/password",
            Some(&laptop),
            change(PASSWORD, new_password),
        )
        .await;
        assert_eq!(changed, StatusCode::NO_CONTENT);

        let (status, sessions) =
            send(app(pool), "GET", "/api/v1/sessions", Some(&laptop), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(sessions.as_array().unwrap().len(), 1);
        for token in [&phone, &ci] {
            let (status, _) = send(app(pool), "GET", "/api/v1/sessions", Some(token), None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED);
        }
        let (status, _) = send(
            app(pool),
            "POST",
            "/api/v1/sessions",
            None,
            Some(
                json!({ "email": "ann@example.com", "password": new_password, "device": "Phone" }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    fn outbox_app(pool: &PgPool, outbox: &Arc<Outbox>) -> Router {
        let mailer: Arc<dyn Mailer> = outbox.clone();
        router(
            state(pool.clone())
                .with_mail(Some(mailer), Some("https://press.example.com".to_owned())),
        )
    }

    #[tokio::test]
    async fn an_invite_goes_by_email_when_the_server_has_mail() {
        let Some(database) = test_database().await else {
            return;
        };
        let (organization, token) = press_with_invite(&database.pool, Role::Administrator).await;
        let (_, administrator) = accept(&database.pool, &token).await;
        let outbox = Arc::new(Outbox::default());
        let path = format!("/api/v1/organizations/{organization}/invites");

        let (status, invite) = send(
            outbox_app(&database.pool, &outbox),
            "POST",
            &path,
            administrator["token"].as_str(),
            Some(json!({ "email": "dee@example.com", "role": "member" })),
        )
        .await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(invite["emailed"], true);
        let mails = outbox.mails();
        assert_eq!(mails.len(), 1);
        assert_eq!(mails[0].to, "dee@example.com");
        assert_eq!(mails[0].subject, "Your invite to Field Press on Presswork");
        let token = invite["token"].as_str().unwrap();
        assert!(mails[0].body.contains(&format!("Invite token: {token}\n")));
        assert!(
            mails[0]
                .body
                .contains("Server address: https://press.example.com\n")
        );

        let (_, without_mail) = send(
            app(&database.pool),
            "POST",
            &path,
            administrator["token"].as_str(),
            Some(json!({ "email": "eve@example.com", "role": "member" })),
        )
        .await;
        assert_eq!(without_mail["emailed"], false);
    }

    #[tokio::test]
    async fn a_forgotten_password_gets_a_reset_token_by_email() {
        let Some(database) = test_database().await else {
            return;
        };
        sign_in_ann(&database.pool).await;
        let outbox = Arc::new(Outbox::default());

        let (status, _) = send(
            outbox_app(&database.pool, &outbox),
            "POST",
            "/api/v1/password-resets",
            None,
            Some(json!({ "email": "ANN@example.com" })),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        let (status, _) = send(
            outbox_app(&database.pool, &outbox),
            "POST",
            "/api/v1/password-resets",
            None,
            Some(json!({ "email": "nobody@example.com" })),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);

        let mails = outbox.mails();
        assert_eq!(mails.len(), 1);
        assert_eq!(mails[0].to, "ann@example.com");
        let token = mails[0]
            .body
            .lines()
            .find_map(|line| line.strip_prefix("Reset token: "))
            .unwrap();
        let (status, _) = send(
            app(&database.pool),
            "POST",
            &format!("/api/v1/password-resets/{token}"),
            None,
            Some(json!({ "password": "a brand new password" })),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn a_reset_request_needs_mail_on_the_server() {
        let (status, body) = send(
            router(state(unreachable())),
            "POST",
            "/api/v1/password-resets",
            None,
            Some(json!({ "email": "ann@example.com" })),
        )
        .await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["code"], "mail_off");
    }

    #[tokio::test]
    async fn too_many_reset_requests_for_one_address_wait() {
        let outbox = Arc::new(Outbox::default());
        let mailer: Arc<dyn Mailer> = outbox.clone();
        let state = state(unreachable()).with_mail(Some(mailer), None);
        let now = std::time::Instant::now();
        for _ in 0..5 {
            state
                .reset_limits
                .start("ann@example.com", None, now)
                .unwrap()
                .failed(now);
        }

        let (status, body) = send(
            router(state),
            "POST",
            "/api/v1/password-resets",
            None,
            Some(json!({ "email": "ann@example.com" })),
        )
        .await;

        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body["code"], "too_many_attempts");
        assert_eq!(
            body["message"],
            "Too many requests. Try again in 15 minutes."
        );
        assert_eq!(outbox.mails(), Vec::new());
    }

    #[tokio::test]
    async fn the_openapi_description_contains_the_link_routes() {
        let (_, body) = get("/api/v1/openapi.json").await;

        for (path, method) in [
            ("/api/v1/invites/{token}/accept", "post"),
            ("/api/v1/password-resets/{token}", "post"),
            ("/api/v1/password-resets", "post"),
            ("/api/v1/organizations/{id}/invites", "post"),
        ] {
            assert!(body["paths"][path][method].is_object(), "{path}");
        }
    }

    #[tokio::test]
    async fn the_openapi_description_contains_the_administration_routes() {
        let (_, body) = get("/api/v1/openapi.json").await;

        for (path, method) in [
            ("/api/v1/organizations/{id}/invites", "get"),
            ("/api/v1/organizations/{id}/invites/{invite}", "delete"),
            ("/api/v1/organizations/{id}/memberships", "get"),
            ("/api/v1/organizations/{id}/memberships/{user}", "patch"),
            ("/api/v1/organizations/{id}/memberships/{user}", "delete"),
            ("/api/v1/organizations/{id}/audit", "get"),
            ("/api/v1/organizations/{id}/overview", "get"),
            ("/api/v1/me", "get"),
            ("/api/v1/me", "patch"),
            ("/api/v1/server/overview", "get"),
            ("/api/v1/server/organizations", "post"),
            ("/api/v1/server/users/{id}", "patch"),
            ("/api/v1/server/users/{id}/password-reset", "post"),
            ("/api/v1/server/jobs", "get"),
        ] {
            assert!(body["paths"][path][method].is_object(), "{path} {method}");
        }
    }

    #[tokio::test]
    async fn administrators_manage_the_members_and_members_cannot() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        let path = format!("/api/v1/organizations/{}/memberships", team.organization);
        let (status, members) = send(
            app(&database.pool),
            "GET",
            &path,
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let emails: Vec<&str> = members
            .as_array()
            .unwrap()
            .iter()
            .map(|member| member["email"].as_str().unwrap())
            .collect();
        assert_eq!(emails.len(), 2);
        assert!(emails.contains(&"bob@example.com"));
        let bob = members
            .as_array()
            .unwrap()
            .iter()
            .find(|member| member["email"] == "bob@example.com")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        for token in [&team.member, &team.outsider] {
            let (status, _) = send(app(&database.pool), "GET", &path, Some(token), None).await;
            assert_ne!(status, StatusCode::OK);
        }

        let (status, changed) = send(
            app(&database.pool),
            "PATCH",
            &format!("{path}/{bob}"),
            Some(&team.administrator),
            Some(json!({ "role": "administrator" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(changed["role"], "administrator");

        let (status, _) = send(
            app(&database.pool),
            "DELETE",
            &format!("{path}/{bob}"),
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(
            app(&database.pool),
            "GET",
            &format!("/api/v1/organizations/{}/projects", team.organization),
            Some(&team.member),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn the_last_administrator_cannot_leave() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        let path = format!("/api/v1/organizations/{}/memberships", team.organization);
        let (_, members) = send(
            app(&database.pool),
            "GET",
            &path,
            Some(&team.administrator),
            None,
        )
        .await;
        let ann = members
            .as_array()
            .unwrap()
            .iter()
            .find(|member| member["email"] == "ann@example.com")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();

        let (status, body) = send(
            app(&database.pool),
            "DELETE",
            &format!("{path}/{ann}"),
            Some(&team.administrator),
            None,
        )
        .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert!(body["message"].as_str().unwrap().contains("administrator"));
    }

    #[tokio::test]
    async fn administrators_see_the_overview_and_members_cannot() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        project(&database.pool, &team).await;
        let path = format!("/api/v1/organizations/{}/overview", team.organization);

        let (status, overview) = send(
            app(&database.pool),
            "GET",
            &path,
            Some(&team.administrator),
            None,
        )
        .await;
        let (refused, _) = send(app(&database.pool), "GET", &path, Some(&team.member), None).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(overview["members"], 2);
        assert_eq!(overview["administrators"], 1);
        assert_eq!(overview["projects"], 1);
        assert_eq!(overview["file_bytes"], 0);
        assert_eq!(refused, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn me_tells_the_user_and_the_server_role() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;

        let (status, me) = send(
            app(&database.pool),
            "GET",
            "/api/v1/me",
            Some(&team.member),
            None,
        )
        .await;
        let (anonymous, _) = send(app(&database.pool), "GET", "/api/v1/me", None, None).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(me["email"], "bob@example.com");
        assert_eq!(me["server_admin"], false);
        assert_eq!(me["summary_email"], "daily");
        assert_eq!(anonymous, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn a_user_changes_the_summary_email() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;

        let (status, changed) = send(
            app(&database.pool),
            "PATCH",
            "/api/v1/me",
            Some(&team.member),
            Some(json!({ "summary_email": "weekly" })),
        )
        .await;
        let (wrong, _) = send(
            app(&database.pool),
            "PATCH",
            "/api/v1/me",
            Some(&team.member),
            Some(json!({ "summary_email": "hourly" })),
        )
        .await;
        let (_, me) = send(
            app(&database.pool),
            "GET",
            "/api/v1/me",
            Some(&team.member),
            None,
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(changed["summary_email"], "weekly");
        assert_eq!(wrong, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(me["summary_email"], "weekly");
    }

    #[tokio::test]
    async fn only_server_administrators_use_the_server_routes() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        for path in [
            "/api/v1/server/overview",
            "/api/v1/server/organizations",
            "/api/v1/server/users",
            "/api/v1/server/jobs",
        ] {
            let (status, _) = send(
                app(&database.pool),
                "GET",
                path,
                Some(&team.administrator),
                None,
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
        }
        server_admin::set_by_email(&database.pool, "ann@example.com", true)
            .await
            .unwrap();

        let (status, overview) = send(
            app(&database.pool),
            "GET",
            "/api/v1/server/overview",
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(overview["users"], 3);
        assert_eq!(overview["server_admins"], 1);
        assert_eq!(overview["version"], env!("CARGO_PKG_VERSION"));

        let outbox = Arc::new(Outbox::default());
        let (status, created) = send(
            outbox_app(&database.pool, &outbox),
            "POST",
            "/api/v1/server/organizations",
            Some(&team.administrator),
            Some(json!({ "name": "Second Press", "administrator": "dee@example.com" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert!(
            created["invite"]["token"]
                .as_str()
                .unwrap()
                .starts_with("pwi_")
        );
        assert_eq!(created["invite"]["emailed"], true);
        let mails = outbox.mails();
        assert_eq!(mails[0].to, "dee@example.com");
        assert!(
            mails[0]
                .body
                .contains("Second Press on Presswork as an administrator.")
        );
        let (_, organizations) = send(
            app(&database.pool),
            "GET",
            "/api/v1/server/organizations",
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(organizations.as_array().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn server_administrators_manage_the_users_and_see_the_jobs() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        server_admin::set_by_email(&database.pool, "ann@example.com", true)
            .await
            .unwrap();

        let (_, users) = send(
            app(&database.pool),
            "GET",
            "/api/v1/server/users",
            Some(&team.administrator),
            None,
        )
        .await;
        let eve = users
            .as_array()
            .unwrap()
            .iter()
            .find(|user| user["email"] == "eve@example.com")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let outbox = Arc::new(Outbox::default());
        let (status, link) = send(
            outbox_app(&database.pool, &outbox),
            "POST",
            &format!("/api/v1/server/users/{eve}/password-reset"),
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let token = link["token"].as_str().unwrap();
        assert!(token.starts_with("pwr_"));
        assert_eq!(link["emailed"], true);
        let mails = outbox.mails();
        assert_eq!(mails[0].to, "eve@example.com");
        assert!(mails[0].body.contains(&format!("Reset token: {token}\n")));
        let (status, promoted) = send(
            app(&database.pool),
            "PATCH",
            &format!("/api/v1/server/users/{eve}"),
            Some(&team.administrator),
            Some(json!({ "server_admin": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(promoted["server_admin"], true);
        let (status, jobs) = send(
            app(&database.pool),
            "GET",
            "/api/v1/server/jobs",
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(jobs, json!([]));
    }

    #[tokio::test]
    async fn an_access_token_cannot_make_a_password_reset() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        server_admin::set_by_email(&database.pool, "ann@example.com", true)
            .await
            .unwrap();
        let (_, made) = send(
            app(&database.pool),
            "POST",
            "/api/v1/access-tokens",
            Some(&team.administrator),
            Some(json!({ "name": "Script" })),
        )
        .await;
        let token = made["token"].as_str().unwrap();
        let (_, users) = send(
            app(&database.pool),
            "GET",
            "/api/v1/server/users",
            Some(token),
            None,
        )
        .await;
        let user = users[0]["id"].as_str().unwrap();

        let (status, _) = send(
            app(&database.pool),
            "POST",
            &format!("/api/v1/server/users/{user}/password-reset"),
            Some(token),
            None,
        )
        .await;

        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn the_audit_log_lists_the_admin_actions_for_administrators_only() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        let invites = format!("/api/v1/organizations/{}/invites", team.organization);
        let audit = format!("/api/v1/organizations/{}/audit", team.organization);
        send(
            app(&database.pool),
            "POST",
            &invites,
            Some(&team.administrator),
            Some(json!({ "email": "dee@example.com", "role": "member" })),
        )
        .await;
        let (_, pending) = send(
            app(&database.pool),
            "GET",
            &invites,
            Some(&team.administrator),
            None,
        )
        .await;
        let invite = pending[0]["id"].as_str().unwrap().to_owned();
        send(
            app(&database.pool),
            "DELETE",
            &format!("{invites}/{invite}"),
            Some(&team.administrator),
            None,
        )
        .await;

        let (status, events) = send(
            app(&database.pool),
            "GET",
            &audit,
            Some(&team.administrator),
            None,
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(events[0]["action"], "invite_revoked");
        assert_eq!(events[1]["action"], "invite_made");
        assert_eq!(events[1]["subject"], "dee@example.com");
        assert_eq!(events[1]["detail"], "member");
        assert_eq!(events[1]["actor_name"], "Someone");
        let (status, _) = send(app(&database.pool), "GET", &audit, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn administrators_see_and_revoke_the_pending_invites() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        let path = format!("/api/v1/organizations/{}/invites", team.organization);
        let (status, _) = send(
            app(&database.pool),
            "POST",
            &path,
            Some(&team.administrator),
            Some(json!({ "email": "dee@example.com", "role": "member" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);

        let (status, pending) = send(
            app(&database.pool),
            "GET",
            &path,
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(pending[0]["email"], "dee@example.com");
        assert!(pending[0].get("token").is_none());
        let invite = pending[0]["id"].as_str().unwrap().to_owned();
        let (status, _) = send(app(&database.pool), "GET", &path, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        let (status, _) = send(
            app(&database.pool),
            "DELETE",
            &format!("{path}/{invite}"),
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, pending) = send(
            app(&database.pool),
            "GET",
            &path,
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(pending, json!([]));
        let (status, _) = send(
            app(&database.pool),
            "DELETE",
            &format!("{path}/{invite}"),
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    struct Team {
        organization: Uuid,
        administrator: String,
        member: String,
        outsider: String,
    }

    async fn team(pool: &PgPool) -> Team {
        let organization = crate::links::create_organization(pool, "Field Press")
            .await
            .unwrap()
            .id;
        let mut tokens = Vec::new();
        for (email, role) in [
            ("ann@example.com", Some(Role::Administrator)),
            ("bob@example.com", Some(Role::Member)),
            ("eve@example.com", None),
        ] {
            let user = crate::accounts::create_user(pool, email, "Someone", PASSWORD)
                .await
                .unwrap();
            if let Some(role) = role {
                sqlx::query(
                    "INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, $3)",
                )
                .bind(organization)
                .bind(user.id)
                .bind(role.as_str())
                .execute(pool)
                .await
                .unwrap();
            }
            let (token, _) = sessions::start(pool, user.id, "Laptop").await.unwrap();
            tokens.push(token);
        }
        let [administrator, member, outsider] = <[String; 3]>::try_from(tokens).unwrap();
        Team {
            organization,
            administrator,
            member,
            outsider,
        }
    }

    async fn project(pool: &PgPool, team: &Team) -> String {
        let (status, body) = send(
            app(pool),
            "POST",
            &format!("/api/v1/organizations/{}/projects", team.organization),
            Some(&team.administrator),
            Some(json!({ "name": "Field Notes" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        body["id"].as_str().unwrap().to_owned()
    }

    /// The kinds of the notifications in the inbox, and the ID of the newest request.
    async fn permission_inbox(pool: &PgPool, token: &str) -> (Vec<Value>, Option<String>) {
        let path = "/api/v1/notifications?permissions=true";
        let (_, inbox) = send(app(pool), "GET", path, Some(token), None).await;
        let found: Vec<Value> = inbox.as_array().unwrap().clone();
        let request = found
            .first()
            .and_then(|notice| notice["permission"]["request"].as_str())
            .map(str::to_owned);
        let kinds = found.into_iter().map(|notice| notice["kind"].clone());
        (kinds.collect(), request)
    }

    #[tokio::test]
    async fn a_member_sees_the_price_after_an_administrator_permits_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let permissions = format!("/api/v1/projects/{project}/permissions");
        let requests = format!("/api/v1/projects/{project}/permission-requests");
        let member = Some(team.member.as_str());
        let administrator = Some(team.administrator.as_str());
        let ask = json!({ "permission": "see_price", "reason": " For the offer " });

        let (_, before) = send(app(pool), "GET", &permissions, member, None).await;
        let (status, asked) = send(app(pool), "POST", &requests, member, Some(ask.clone())).await;
        send(app(pool), "POST", &requests, member, Some(ask)).await;

        assert_eq!(
            before,
            json!([
                { "permission": "see_price", "allowed": false, "requested": false },
                { "permission": "use_claude", "allowed": false, "requested": false },
            ])
        );
        assert_eq!(status, StatusCode::OK);
        assert_eq!(asked["requested"], true);
        let (kinds, request) = permission_inbox(pool, &team.administrator).await;
        assert_eq!(kinds, ["permission_requested"]);
        let answer = format!("/api/v1/permission-requests/{}/answer", request.unwrap());
        let week = Some(json!({ "answer": "week" }));
        let (own, _) = send(app(pool), "POST", &answer, member, week.clone()).await;
        let (first, _) = send(app(pool), "POST", &answer, administrator, week.clone()).await;
        let (second, _) = send(app(pool), "POST", &answer, administrator, week).await;
        assert_eq!(own, StatusCode::FORBIDDEN);
        assert_eq!(first, StatusCode::NO_CONTENT);
        assert_eq!(second, StatusCode::CONFLICT);
        let (_, after) = send(app(pool), "GET", &permissions, member, None).await;
        assert_eq!(after[0]["allowed"], true);
        assert!(after[0]["until"].is_string());
        let (kinds, _) = permission_inbox(pool, &team.member).await;
        assert_eq!(kinds, ["permission_answered"]);
    }

    #[tokio::test]
    async fn a_refusal_and_the_end_of_the_time_permit_nothing() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let permissions = format!("/api/v1/projects/{project}/permissions");
        let requests = format!("/api/v1/projects/{project}/permission-requests");
        let member = Some(team.member.as_str());
        for (answer, ends) in [("refused", ""), ("day", ", ends_at = now()")] {
            let ask = json!({ "permission": "see_price" });
            send(app(pool), "POST", &requests, member, Some(ask)).await;
            let (_, request) = permission_inbox(pool, &team.administrator).await;
            let request = request.unwrap();
            let path = format!("/api/v1/permission-requests/{request}/answer");
            let decision = Some(json!({ "answer": answer }));
            let (status, _) = send(
                app(pool),
                "POST",
                &path,
                Some(&team.administrator),
                decision,
            )
            .await;
            assert_eq!(status, StatusCode::NO_CONTENT);
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "UPDATE permission_requests SET answer = answer{ends}"
            )))
            .execute(pool)
            .await
            .unwrap();

            let (_, state) = send(app(pool), "GET", &permissions, member, None).await;

            assert_eq!(
                state,
                json!([
                    { "permission": "see_price", "allowed": false, "requested": false },
                    { "permission": "use_claude", "allowed": false, "requested": false },
                ]),
                "{answer}"
            );
        }
    }

    #[tokio::test]
    async fn an_administrator_has_each_permission_and_a_stranger_sees_no_project() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let permissions = format!("/api/v1/projects/{project}/permissions");
        let requests = format!("/api/v1/projects/{project}/permission-requests");
        let ask = |permission: &str, reason: &str| {
            Some(json!({ "permission": permission, "reason": reason }))
        };
        let administrator = Some(team.administrator.as_str());

        let (_, own) = send(app(pool), "GET", &permissions, administrator, None).await;
        let price = ask("see_price", "");
        let (_, asked) = send(app(pool), "POST", &requests, administrator, price).await;
        let (stranger, _) = send(app(pool), "GET", &permissions, Some(&team.outsider), None).await;
        let other = ask("print_money", "");
        let (unknown, _) = send(app(pool), "POST", &requests, Some(&team.member), other).await;
        let long = ask("see_price", &"a".repeat(501));
        let (too_long, _) = send(app(pool), "POST", &requests, Some(&team.member), long).await;

        assert_eq!(own[0], asked);
        assert_eq!(asked["allowed"], true);
        assert_eq!(asked["requested"], false);
        assert_eq!(stranger, StatusCode::NOT_FOUND);
        assert_eq!(unknown, StatusCode::BAD_REQUEST);
        assert_eq!(too_long, StatusCode::BAD_REQUEST);
        assert_eq!(permission_inbox(pool, &team.administrator).await.0, [""; 0]);
    }

    #[tokio::test]
    async fn an_older_client_gets_no_events_about_permissions() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let requests = format!("/api/v1/projects/{project}/permission-requests");
        let ask = Some(json!({ "permission": "see_price" }));
        send(app(pool), "POST", &requests, Some(&team.member), ask).await;
        let audit = format!("/api/v1/organizations/{}/audit", team.organization);
        let new_audit = format!("{audit}?permissions=true");
        let administrator = Some(team.administrator.as_str());

        let (_, old) = send(app(pool), "GET", &audit, administrator, None).await;
        let (_, new) = send(app(pool), "GET", &new_audit, administrator, None).await;
        let (_, inbox) = send(
            app(pool),
            "GET",
            "/api/v1/notifications",
            administrator,
            None,
        )
        .await;

        assert_eq!(old, json!([]));
        assert_eq!(new[0]["action"], "permission_requested");
        assert_eq!(new[0]["detail"], "see_price: Field Notes");
        assert_eq!(inbox, json!([]));
    }

    async fn open_page(router: Router, request: Request<Body>) -> (StatusCode, HeaderMap, Bytes) {
        let response = router.oneshot(request).await.unwrap();
        let (status, headers) = (response.status(), response.headers().clone());
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, headers, bytes)
    }

    fn read(path: &str) -> Request<Body> {
        Request::get(path).body(Body::empty()).unwrap()
    }

    fn put_page(proof: &str, page: i32, token: &str, image: Vec<u8>) -> Request<Body> {
        Request::put(format!("/api/v1/proofs/{proof}/pages/{page}"))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "image/png")
            .body(Body::from(image))
            .unwrap()
    }

    fn comment_form(link: &str, body: &'static str) -> Request<Body> {
        Request::post(format!("{link}/comments"))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap()
    }

    #[tokio::test]
    async fn a_reader_without_an_account_reads_a_proof_and_comments_on_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let library = Library::in_memory().unwrap();
        let app = || router(AppState::new(pool.clone(), library.clone()));
        let proofs = format!("/api/v1/projects/{project}/proofs");
        let new = json!({ "title": "First proof", "pages": ["Paper", "Ink"] });

        let (status, made) = send(app(), "POST", &proofs, Some(&team.member), Some(new)).await;
        assert_eq!(status, StatusCode::CREATED);
        let id = made["proof"]["id"].as_str().unwrap().to_owned();
        let link = format!("/proofs/{}", made["token"].as_str().unwrap());
        let image = crate::proofs::tiny_png();
        let first = put_page(&id, 1, &team.member, image.clone());
        assert_eq!(open_page(app(), first).await.0, StatusCode::NO_CONTENT);
        let (status, ..) = open_page(app(), read(&link)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "page 2 has no image");
        let second = put_page(&id, 2, &team.member, image.clone());
        assert_eq!(open_page(app(), second).await.0, StatusCode::NO_CONTENT);

        let (status, headers, page) = open_page(app(), read(&link)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["referrer-policy"], "no-referrer");
        assert!(String::from_utf8_lossy(&page).contains("First proof"));
        let (status, headers, bytes) = open_page(app(), read(&format!("{link}/pages/2"))).await;
        assert_eq!((status, bytes.to_vec()), (StatusCode::OK, image));
        assert_eq!(headers["content-type"], "image/png");

        let form = comment_form(&link, "page=2&x=0.25&y=0.5&name=Cleo&text=A+wide+space.");
        let (status, headers, _) = open_page(app(), form).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(headers["location"], format!("{link}#page-2"));
        for (wrong, status) in [
            ("page=2&name=&text=Hello", StatusCode::BAD_REQUEST),
            ("page=2&name=Cleo&text=+", StatusCode::BAD_REQUEST),
            ("name=Cleo", StatusCode::BAD_REQUEST),
            ("page=3&name=Cleo&text=Hello", StatusCode::NOT_FOUND),
        ] {
            let form = comment_form(&link, wrong);
            assert_eq!(open_page(app(), form).await.0, status, "{wrong}");
        }
        let comments = format!("/api/v1/proofs/{id}/comments");
        let (_, found) = send(app(), "GET", &comments, Some(&team.administrator), None).await;
        assert_eq!(found.as_array().unwrap().len(), 1);
        assert_eq!(found[0]["page"], 2);
        assert_eq!(found[0]["x"], 0.25);
        assert_eq!(found[0]["author_name"], "Cleo");
        assert_eq!(found[0]["text"], "A wide space.");
        let more = comment_form(&link, "page=1&name=Cleo&text=One+more.");
        assert_eq!(open_page(app(), more).await.0, StatusCode::SEE_OTHER);
        let inbox = "/api/v1/notifications?proofs=true";
        let (_, told) = send(app(), "GET", inbox, Some(&team.member), None).await;
        assert_eq!(
            told.as_array().unwrap().len(),
            1,
            "one entry for each reader"
        );
        assert_eq!(told[0]["kind"], "replied");
        assert_eq!(told[0]["actor_name"], "Cleo");
        assert_eq!(told[0]["excerpt"], "A wide space.");
        assert_eq!(told[0]["proof"]["title"], "First proof");
        assert_eq!(told[0]["proof"]["page"], 2);
        for (path, token) in [
            ("/api/v1/notifications", &team.member),
            (inbox, &team.administrator),
        ] {
            let (_, none) = send(app(), "GET", path, Some(token), None).await;
            assert_eq!(none, json!([]), "{path}");
        }
        let mail = summary(pool).await;
        assert!(mail.contains("Cleo wrote a comment on a proof."), "{mail}");
    }

    /// The text of the only email that waits.
    async fn summary(pool: &PgPool) -> String {
        let outbox = Outbox::default();
        let later = jiff::Timestamp::now() + jiff::SignedDuration::from_hours(2);
        crate::summaries::send_due(pool, &outbox, None, later)
            .await
            .unwrap();
        let [mail] = <[_; 1]>::try_from(outbox.mails()).unwrap();
        mail.body
    }

    async fn inbox_of_the_administrator(
        state: &AppState,
        team: &Team,
    ) -> tokio::sync::mpsc::UnboundedReceiver<crate::hub::Outgoing> {
        let (outbox, inbox) = tokio::sync::mpsc::unbounded_channel();
        let administrator = sessions::identify(&state.database, &team.administrator)
            .await
            .unwrap()
            .unwrap();
        state
            .hub
            .greet(administrator, 1, presswork_api::live::PROTOCOL, outbox)
            .await;
        inbox
    }

    #[tokio::test]
    async fn the_members_hear_of_a_new_proof_a_comment_and_a_closed_link() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let state = AppState::new(pool.clone(), Library::in_memory().unwrap());
        let mut inbox = inbox_of_the_administrator(&state, &team).await;
        let app = || router(state.clone());
        let proofs = format!("/api/v1/projects/{project}/proofs");
        let new = json!({ "title": "First proof", "pages": [""] });

        let (_, made) = send(app(), "POST", &proofs, Some(&team.member), Some(new)).await;
        let id = made["proof"]["id"].as_str().unwrap().to_owned();
        let page = put_page(&id, 1, &team.member, crate::proofs::tiny_png());
        assert_eq!(open_page(app(), page).await.0, StatusCode::NO_CONTENT);
        let link = format!("/proofs/{}", made["token"].as_str().unwrap());
        let form = comment_form(&link, "page=1&name=Cleo&text=Good.");
        assert_eq!(open_page(app(), form).await.0, StatusCode::SEE_OTHER);
        let path = format!("/api/v1/proofs/{id}");
        send(app(), "DELETE", &path, Some(&team.member), None).await;

        let told = presswork_api::live::ServerMessage::ProofChanged {
            project: project.parse().unwrap(),
            proof: id.parse().unwrap(),
        };
        for step in ["made", "comment", "closed"] {
            let sent = inbox.try_recv();
            assert!(
                matches!(&sent, Ok(crate::hub::Outgoing::Message(message)) if *message == told),
                "{step}"
            );
        }
    }

    #[tokio::test]
    async fn a_closed_or_old_proof_does_not_open_and_keeps_its_comments() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let library = Library::in_memory().unwrap();
        let app = || router(AppState::new(pool.clone(), library.clone()));
        let proofs = format!("/api/v1/projects/{project}/proofs");
        let mut made = Vec::new();
        for title in ["First proof", "Second proof"] {
            let new = json!({ "title": title, "days": 7, "pages": [""] });
            let (_, proof) = send(app(), "POST", &proofs, Some(&team.member), Some(new)).await;
            let id = proof["proof"]["id"].as_str().unwrap().to_owned();
            let page = put_page(&id, 1, &team.member, crate::proofs::tiny_png());
            assert_eq!(open_page(app(), page).await.0, StatusCode::NO_CONTENT);
            made.push((id, format!("/proofs/{}", proof["token"].as_str().unwrap())));
        }
        let (closed, closed_link) = &made[0];
        let form = comment_form(closed_link, "page=1&name=Cleo&text=Good.");
        assert_eq!(open_page(app(), form).await.0, StatusCode::SEE_OTHER);
        let path = format!("/api/v1/proofs/{closed}");

        let (outsider, _) = send(app(), "DELETE", &path, Some(&team.outsider), None).await;
        assert_eq!(outsider, StatusCode::NOT_FOUND);
        let (status, _) = send(app(), "DELETE", &path, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        sqlx::query("UPDATE proofs SET expires_at = now() WHERE title = 'Second proof'")
            .execute(pool)
            .await
            .unwrap();

        for (_, link) in &made {
            for path in [link.clone(), format!("{link}/pages/1")] {
                let (status, ..) = open_page(app(), read(&path)).await;
                assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            }
        }
        let new = json!({ "title": "Third proof", "pages": [""] });
        send(app(), "POST", &proofs, Some(&team.member), Some(new)).await;
        let (_, list) = send(app(), "GET", &proofs, Some(&team.member), None).await;
        let titles: Vec<&str> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|proof| proof["title"].as_str().unwrap())
            .collect();
        assert_eq!(titles, ["Third proof", "First proof"]);
        assert_eq!(list[1]["open"], false);
        assert_eq!(list[1]["comment_count"], 1);
    }

    #[tokio::test]
    async fn a_proof_needs_a_title_pages_and_a_time_in_the_limits() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let proofs = format!("/api/v1/projects/{project}/proofs");

        for wrong in [
            json!({ "title": " ", "pages": [""] }),
            json!({ "title": "Proof", "pages": [] }),
            json!({ "title": "Proof", "pages": [""], "days": 0 }),
            json!({ "title": "Proof", "pages": [""], "days": 366 }),
        ] {
            let (status, _) =
                send(app(pool), "POST", &proofs, Some(&team.member), Some(wrong)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }
        let new = json!({ "title": "Proof", "pages": [""] });
        let (status, _) = send(
            app(pool),
            "POST",
            &proofs,
            Some(&team.outsider),
            Some(new.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (_, made) = send(app(pool), "POST", &proofs, Some(&team.member), Some(new)).await;
        let id = made["proof"]["id"].as_str().unwrap();
        let page = put_page(id, 1, &team.member, b"%PDF-1.7".to_vec());
        assert_eq!(open_page(app(pool), page).await.0, StatusCode::BAD_REQUEST);
    }

    async fn task(pool: &PgPool, project: &str, token: &str) -> String {
        let (status, body) = send(
            app(pool),
            "POST",
            &format!("/api/v1/projects/{project}/tasks"),
            Some(token),
            Some(json!({ "title": "Proof the cover", "due_date": "2026-11-23" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(body["state"], "to_do");
        body["id"].as_str().unwrap().to_owned()
    }

    #[tokio::test]
    async fn members_see_their_organizations_and_projects() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        let project = project(&database.pool, &team).await;

        let (status, memberships) = send(
            app(&database.pool),
            "GET",
            "/api/v1/organizations",
            Some(&team.member),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(memberships[0]["name"], "Field Press");
        assert_eq!(memberships[0]["role"], "member");

        let path = format!("/api/v1/organizations/{}/projects", team.organization);
        let (status, projects) =
            send(app(&database.pool), "GET", &path, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(projects[0]["id"], project);

        let (status, _) = send(
            app(&database.pool),
            "GET",
            &path,
            Some(&team.outsider),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn only_administrators_make_and_rename_projects() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        let project = project(&database.pool, &team).await;

        let (status, body) = send(
            app(&database.pool),
            "POST",
            &format!("/api/v1/organizations/{}/projects", team.organization),
            Some(&team.member),
            Some(json!({ "name": "Other" })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");

        let path = format!("/api/v1/projects/{project}");
        let rename = json!({ "name": "Field Notes, 2nd edition" });
        let (status, _) = send(
            app(&database.pool),
            "PATCH",
            &path,
            Some(&team.member),
            Some(rename.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, renamed) = send(
            app(&database.pool),
            "PATCH",
            &path,
            Some(&team.administrator),
            Some(rename),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["name"], "Field Notes, 2nd edition");
    }

    #[tokio::test]
    async fn only_administrators_archive_delete_and_restore_projects() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let state = format!("/api/v1/projects/{project}/state");
        let removed = format!("/api/v1/organizations/{}/removed", team.organization);
        let set = |token, value| {
            let (state, change) = (state.clone(), json!({ "state": value }));
            async move {
                send(app(pool), "PUT", &state, Some(token), Some(change))
                    .await
                    .0
            }
        };

        assert_eq!(set(&team.member, "archived").await, StatusCode::FORBIDDEN);
        assert_eq!(set(&team.outsider, "deleted").await, StatusCode::NOT_FOUND);
        assert_eq!(
            set(&team.administrator, "archived").await,
            StatusCode::NO_CONTENT
        );
        let (_, seen) = send(app(pool), "GET", &removed, Some(&team.member), None).await;
        assert_eq!(seen["projects"][0]["name"], "Field Notes");

        assert_eq!(
            set(&team.administrator, "deleted").await,
            StatusCode::NO_CONTENT
        );
        let (_, seen) = send(app(pool), "GET", &removed, Some(&team.member), None).await;
        assert_eq!(seen["projects"], json!([]));
        let (_, seen) = send(app(pool), "GET", &removed, Some(&team.administrator), None).await;
        assert_eq!(seen["projects"][0]["removal"]["state"], "deleted");
        let documents = format!("/api/v1/projects/{project}/documents");
        let (status, _) = send(app(pool), "GET", &documents, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        assert_eq!(
            set(&team.administrator, "active").await,
            StatusCode::NO_CONTENT
        );
        let (status, _) = send(app(pool), "GET", &documents, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        let audit = format!("/api/v1/organizations/{}/audit", team.organization);
        let (_, old) = send(app(pool), "GET", &audit, Some(&team.administrator), None).await;
        assert_eq!(old, json!([]));
        let audit = format!("{audit}?items=true");
        let (_, events) = send(app(pool), "GET", &audit, Some(&team.administrator), None).await;
        let actions: Vec<&Value> = events
            .as_array()
            .unwrap()
            .iter()
            .map(|event| &event["action"])
            .collect();
        assert_eq!(
            actions,
            ["project_restored", "project_deleted", "project_archived"]
        );
    }

    #[tokio::test]
    async fn members_make_change_and_complete_tasks() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        let project = project(&database.pool, &team).await;
        let task = task(&database.pool, &project, &team.member).await;

        let (status, changed) = send(
            app(&database.pool),
            "PATCH",
            &format!("/api/v1/tasks/{task}"),
            Some(&team.member),
            Some(json!({ "state": "done", "due_date": null })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(changed["state"], "done");
        assert_eq!(changed["due_date"], Value::Null);
        assert_eq!(changed["title"], "Proof the cover");

        let (status, tasks) = send(
            app(&database.pool),
            "GET",
            &format!("/api/v1/projects/{project}/tasks"),
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(tasks[0]["state"], "done");
    }

    #[tokio::test]
    async fn members_add_complete_and_delete_checklist_items() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let task = task(pool, &project, &team.administrator).await;
        let checklist = format!("/api/v1/tasks/{task}/checklist");
        let new = json!({ "text": "Width of the spine" });

        let outsider = send(
            app(pool),
            "POST",
            &checklist,
            Some(&team.outsider),
            Some(new.clone()),
        );
        assert_eq!(outsider.await.0, StatusCode::NOT_FOUND);
        let (status, added) =
            send(app(pool), "POST", &checklist, Some(&team.member), Some(new)).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(added["checklist"][0]["text"], "Width of the spine");
        assert_eq!(added["checklist"][0]["done_at"], Value::Null);

        let item = added["checklist"][0]["id"].as_str().unwrap();
        let item = format!("{checklist}/{item}");
        let (status, completed) = send(
            app(pool),
            "PATCH",
            &item,
            Some(&team.member),
            Some(json!({ "done": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(completed["checklist"][0]["done_at"].is_string());
        assert!(completed["checklist"][0]["done_by"].is_string());
        assert_eq!(completed["state"], "to_do");

        let (status, deleted) = send(app(pool), "DELETE", &item, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(deleted["checklist"], json!([]));
    }

    #[tokio::test]
    async fn administrators_make_templates_and_members_use_them() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let templates = format!("/api/v1/organizations/{}/task-templates", team.organization);
        let new = json!({
            "name": "Book",
            "steps": [{ "title": "Copyedit", "days_before": 90, "checklist": ["Names"] }]
        });
        let create = |token: String| {
            let (templates, new) = (templates.clone(), new.clone());
            async move { send(app(pool), "POST", &templates, Some(&token), Some(new)).await }
        };

        assert_eq!(create(team.member.clone()).await.0, StatusCode::FORBIDDEN);
        assert_eq!(create(team.outsider.clone()).await.0, StatusCode::NOT_FOUND);
        let (status, made) = create(team.administrator.clone()).await;
        assert_eq!(status, StatusCode::CREATED);
        let (status, again) = create(team.administrator.clone()).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(again["code"], "conflict");

        let (status, list) = send(app(pool), "GET", &templates, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list, json!([made]));

        let (status, tasks) = send(
            app(pool),
            "POST",
            &format!("/api/v1/projects/{project}/tasks/batch"),
            Some(&team.member),
            Some(json!({ "tasks": [
                { "title": "Copyedit", "due_date": "2027-01-01", "checklist": ["Names"] },
                { "title": "Print" }
            ] })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(tasks[0]["checklist"][0]["text"], "Names");
        assert_eq!(tasks[1]["due_date"], Value::Null);

        let template = format!("/api/v1/task-templates/{}", made["id"].as_str().unwrap());
        let refused = send(app(pool), "DELETE", &template, Some(&team.member), None).await;
        assert_eq!(refused.0, StatusCode::FORBIDDEN);
        let gone = send(
            app(pool),
            "DELETE",
            &template,
            Some(&team.administrator),
            None,
        );
        assert_eq!(gone.await.0, StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn a_member_deletes_only_their_own_tasks() {
        let Some(database) = test_database().await else {
            return;
        };
        let team = team(&database.pool).await;
        let project = project(&database.pool, &team).await;
        let administrators_task = task(&database.pool, &project, &team.administrator).await;
        let members_task = task(&database.pool, &project, &team.member).await;
        let pool = &database.pool;

        assert_eq!(
            delete_task(pool, &administrators_task, &team.member).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            delete_task(pool, &members_task, &team.outsider).await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            delete_task(pool, &members_task, &team.member).await,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            delete_task(pool, &administrators_task, &team.administrator).await,
            StatusCode::NO_CONTENT
        );
    }

    async fn delete_task(pool: &PgPool, task: &str, token: &str) -> StatusCode {
        send(
            app(pool),
            "DELETE",
            &format!("/api/v1/tasks/{task}"),
            Some(token),
            None,
        )
        .await
        .0
    }

    #[tokio::test]
    async fn the_openapi_description_contains_the_project_and_task_routes() {
        let (_, body) = get("/api/v1/openapi.json").await;

        for (path, method) in [
            ("/api/v1/organizations", "get"),
            ("/api/v1/organizations/{id}/projects", "get"),
            ("/api/v1/organizations/{id}/projects", "post"),
            ("/api/v1/projects/{id}", "patch"),
            ("/api/v1/projects/{id}/state", "put"),
            ("/api/v1/organizations/{id}/removed", "get"),
            ("/api/v1/organizations/{id}/packages/{name}/state", "put"),
            ("/api/v1/organizations/{id}/stages", "get"),
            ("/api/v1/projects/{id}/stage", "put"),
            ("/api/v1/organizations/{id}/library/quotations", "post"),
            ("/api/v1/organizations/{id}/isbns", "get"),
            ("/api/v1/organizations/{id}/isbns", "post"),
            ("/api/v1/organizations/{id}/isbns/{digits}", "put"),
            ("/api/v1/organizations/{id}/isbns/{digits}", "delete"),
            ("/api/v1/organizations/{id}/isbns/{digits}/free", "post"),
            ("/api/v1/projects/{id}/isbns", "get"),
            ("/api/v1/projects/{id}/isbns", "post"),
            ("/api/v1/editions/{id}/text-fixes", "get"),
            ("/api/v1/editions/{id}/text-fixes", "post"),
            ("/api/v1/editions/{id}/annotations", "get"),
            ("/api/v1/editions/{id}/annotations", "post"),
            ("/api/v1/annotations/{id}", "patch"),
            ("/api/v1/annotations/{id}", "delete"),
            ("/api/v1/annotations/{id}/replies", "post"),
            ("/api/v1/annotations/{id}/replies/{reply}", "delete"),
            ("/api/v1/organizations/{id}/house-style", "get"),
            ("/api/v1/organizations/{id}/house-style", "put"),
            ("/api/v1/projects/{id}/tasks", "get"),
            ("/api/v1/projects/{id}/tasks", "post"),
            ("/api/v1/tasks", "get"),
            ("/api/v1/tasks/{id}", "patch"),
            ("/api/v1/tasks/{id}", "delete"),
            ("/api/v1/tasks/{id}/comments", "get"),
            ("/api/v1/tasks/{id}/comments", "post"),
            ("/api/v1/tasks/{id}/checklist", "post"),
            ("/api/v1/tasks/{id}/checklist/{item}", "patch"),
            ("/api/v1/tasks/{id}/checklist/{item}", "delete"),
            ("/api/v1/projects/{id}/tasks/batch", "post"),
            ("/api/v1/organizations/{id}/task-templates", "get"),
            ("/api/v1/organizations/{id}/task-templates", "post"),
            ("/api/v1/task-templates/{id}", "put"),
            ("/api/v1/task-templates/{id}", "delete"),
            ("/api/v1/projects/{id}/permissions", "get"),
            ("/api/v1/projects/{id}/permission-requests", "post"),
            ("/api/v1/permission-requests/{id}/answer", "post"),
        ] {
            assert!(body["paths"][path][method].is_object(), "{method} {path}");
        }
    }

    #[tokio::test]
    async fn members_open_answer_and_resolve_tickets_on_a_document() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let (_, main) = document(pool, &project, &team.member, "main.typ").await;
        let main = main["id"].as_str().unwrap().to_owned();
        let tickets = format!("/api/v1/documents/{main}/tickets");
        let new = json!({
            "anchor": { "start": [1, 2], "end": [3], "quote": "fourtwelve" },
            "text": "Which number is correct?"
        });

        let (status, _) = send(
            app(pool),
            "POST",
            &tickets,
            Some(&team.outsider),
            Some(new.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, ticket) =
            send(app(pool), "POST", &tickets, Some(&team.member), Some(new)).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(ticket["state"], "open");
        assert_eq!(ticket["anchor"]["quote"], "fourtwelve");
        assert_eq!(ticket["comments"][0]["text"], "Which number is correct?");
        let id = ticket["id"].as_str().unwrap().to_owned();

        let (status, answered) = send(
            app(pool),
            "POST",
            &format!("/api/v1/tickets/{id}/comments"),
            Some(&team.administrator),
            Some(json!({ "text": "Twelve." })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(answered["comments"][1]["text"], "Twelve.");
        let (status, resolved) = send(
            app(pool),
            "PATCH",
            &format!("/api/v1/tickets/{id}"),
            Some(&team.member),
            Some(json!({ "state": "resolved" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(resolved["state"], "resolved");

        let (status, list) = send(app(pool), "GET", &tickets, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list, json!([resolved]));
        let (status, _) = send(app(pool), "GET", &tickets, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn the_open_tickets_of_a_project_come_in_the_sequence_of_its_files() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let mut ids = Vec::new();
        for (path, words) in [
            ("main.typ", "Done?"),
            ("chapters/two.typ", "Which paper?"),
            ("chapters/one.typ", "Which ink?"),
        ] {
            let (_, document) = document(pool, &project, &team.member, path).await;
            let (_, ticket) = send(
                app(pool),
                "POST",
                &format!(
                    "/api/v1/documents/{}/tickets",
                    document["id"].as_str().unwrap()
                ),
                Some(&team.member),
                Some(json!({
                    "anchor": { "start": [1], "end": [2], "quote": "text" },
                    "text": words
                })),
            )
            .await;
            ids.push(ticket["id"].as_str().unwrap().to_owned());
        }
        send(
            app(pool),
            "PATCH",
            &format!("/api/v1/tickets/{}", ids[0]),
            Some(&team.member),
            Some(json!({ "state": "resolved" })),
        )
        .await;
        let path = format!("/api/v1/projects/{project}/tickets");

        let (status, open) = send(app(pool), "GET", &path, Some(&team.member), None).await;

        assert_eq!(status, StatusCode::OK);
        let words: Vec<&str> = open
            .as_array()
            .unwrap()
            .iter()
            .map(|ticket| ticket["comments"][0]["text"].as_str().unwrap())
            .collect();
        assert_eq!(words, ["Which ink?", "Which paper?"]);
        let (status, _) = send(app(pool), "GET", &path, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_person_gets_the_open_tickets_that_are_for_them() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let (_, main) = document(pool, &project, &team.member, "main.typ").await;
        let tickets = format!("/api/v1/documents/{}/tickets", main["id"].as_str().unwrap());
        let (_, me) = send(app(pool), "GET", "/api/v1/me", Some(&team.member), None).await;
        let mut made = Vec::new();
        for words in ["Which width?", "Which height?", "Which color?"] {
            let new =
                json!({ "anchor": { "start": [1], "end": [2], "quote": "148 mm" }, "text": words });
            let (_, ticket) =
                send(app(pool), "POST", &tickets, Some(&team.member), Some(new)).await;
            made.push(format!(
                "/api/v1/tickets/{}",
                ticket["id"].as_str().unwrap()
            ));
        }
        for (ticket, change) in [
            (&made[0], json!({ "assignee_id": me["id"] })),
            (
                &made[1],
                json!({ "assignee_id": me["id"], "state": "resolved" }),
            ),
        ] {
            let (status, _) =
                send(app(pool), "PATCH", ticket, Some(&team.member), Some(change)).await;
            assert_eq!(status, StatusCode::OK);
        }

        let (status, mine) = send(
            app(pool),
            "GET",
            "/api/v1/tickets",
            Some(&team.member),
            None,
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(mine.as_array().unwrap().len(), 1);
        assert_eq!(mine[0]["path"], "main.typ");
        assert_eq!(mine[0]["project_id"], project);
        assert_eq!(mine[0]["ticket"]["comments"][0]["text"], "Which width?");
        let (_, others) = send(
            app(pool),
            "GET",
            "/api/v1/tickets",
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(others, json!([]));
    }

    #[tokio::test]
    async fn assignments_mentions_and_replies_go_to_the_inbox() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        for (email, name) in [("ann@example.com", "Ann"), ("bob@example.com", "Bob")] {
            sqlx::query("UPDATE users SET name = $2 WHERE email = $1")
                .bind(email)
                .bind(name)
                .execute(pool)
                .await
                .unwrap();
        }
        let project = project(pool, &team).await;
        let (_, main) = document(pool, &project, &team.member, "main.typ").await;
        let main = main["id"].as_str().unwrap().to_owned();
        let members = format!("/api/v1/organizations/{}/members", team.organization);

        let (status, people) = send(app(pool), "GET", &members, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        let names: Vec<&str> = people
            .as_array()
            .unwrap()
            .iter()
            .map(|person| person["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Ann", "Bob"]);
        let ann = people[0]["id"].as_str().unwrap().to_owned();
        let (status, _) = send(app(pool), "GET", &members, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let new = json!({
            "anchor": { "start": [1], "end": [2], "quote": "fourtwelve" },
            "text": "@Ann which number is correct?"
        });
        let (_, ticket) = send(
            app(pool),
            "POST",
            &format!("/api/v1/documents/{main}/tickets"),
            Some(&team.member),
            Some(new),
        )
        .await;
        let id = ticket["id"].as_str().unwrap().to_owned();
        let (status, assigned) = send(
            app(pool),
            "PATCH",
            &format!("/api/v1/tickets/{id}"),
            Some(&team.member),
            Some(json!({ "assignee_id": ann })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(assigned["assignee"]["name"], "Ann");
        assert_eq!(assigned["state"], "open");
        send(
            app(pool),
            "POST",
            &format!("/api/v1/tickets/{id}/comments"),
            Some(&team.administrator),
            Some(json!({ "text": "Twelve." })),
        )
        .await;

        let inbox = inbox_of(pool, &team.administrator).await;
        let kinds: Vec<&str> = inbox
            .as_array()
            .unwrap()
            .iter()
            .map(|notification| notification["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["assigned", "mentioned"]);
        assert_eq!(inbox[1]["actor_name"], "Bob");
        assert_eq!(inbox[1]["path"], "main.typ");
        let replies = inbox_of(pool, &team.member).await;
        assert_eq!(replies[0]["kind"], "replied");
        assert_eq!(replies[0]["excerpt"], "Twelve.");
        assert_eq!(replies.as_array().unwrap().len(), 1);

        let read = json!({ "ids": [inbox[0]["id"]] });
        assert_eq!(
            mark_read(pool, &team.administrator, read).await,
            StatusCode::NO_CONTENT
        );
        let inbox = inbox_of(pool, &team.administrator).await;
        assert_eq!(inbox[0]["read"], true);
        assert_eq!(inbox[1]["read"], false);
        let too_many: Vec<Uuid> = (0..201).map(|_| Uuid::now_v7()).collect();
        assert_eq!(
            mark_read(pool, &team.administrator, json!({ "ids": too_many })).await,
            StatusCode::BAD_REQUEST
        );
    }

    fn totp(secret: &[u8], ahead: i64) -> String {
        let step = jiff::Timestamp::now().as_second().div_euclid(30) + ahead;
        format!("{:06}", crate::two_factor::code_at(secret, step))
    }

    async fn two_factor_on(pool: &PgPool, token: &str) -> (Vec<u8>, Vec<String>) {
        let (status, setup) = send(
            app(pool),
            "POST",
            "/api/v1/me/two-factor/setup",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            setup["uri"]
                .as_str()
                .unwrap()
                .starts_with("otpauth://totp/Presswork:ann%40example.com?")
        );
        let secret = data_encoding::BASE32_NOPAD
            .decode(setup["secret"].as_str().unwrap().as_bytes())
            .unwrap();
        let turn_on = |code: &str| Some(json!({ "code": code }));
        let (status, _) = send(
            app(pool),
            "POST",
            "/api/v1/me/two-factor",
            Some(token),
            turn_on("abcdef"),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, codes) = send(
            app(pool),
            "POST",
            "/api/v1/me/two-factor",
            Some(token),
            turn_on(&totp(&secret, 0)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let codes: Vec<String> = serde_json::from_value(codes["codes"].clone()).unwrap();
        assert_eq!(codes.len(), 10);
        let (_, me) = send(app(pool), "GET", "/api/v1/me", Some(token), None).await;
        assert_eq!(me["two_factor"], true);
        (secret, codes)
    }

    #[tokio::test]
    async fn two_factor_sign_in_asks_for_a_code_after_the_password() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let token = sign_in_ann(pool).await["token"]
            .as_str()
            .unwrap()
            .to_owned();
        let (secret, codes) = two_factor_on(pool, &token).await;
        let sign_in = |password: &str, code: Option<&str>| {
            Some(json!({
                "email": "ann@example.com",
                "password": password,
                "device": "Phone",
                "code": code
            }))
        };
        let sessions = "/api/v1/sessions";
        let (status, body) = send(app(pool), "POST", sessions, None, sign_in("wrong", None)).await;
        assert_eq!(
            (status, &body["code"]),
            (StatusCode::UNAUTHORIZED, &json!("wrong_credentials"))
        );
        let (status, body) = send(app(pool), "POST", sessions, None, sign_in(PASSWORD, None)).await;
        assert_eq!(
            (status, &body["code"]),
            (StatusCode::UNAUTHORIZED, &json!("code_required"))
        );
        let (status, body) = send(
            app(pool),
            "POST",
            sessions,
            None,
            sign_in(PASSWORD, Some("zzzzz-zzzzz")),
        )
        .await;
        assert_eq!(
            (status, &body["code"]),
            (StatusCode::UNAUTHORIZED, &json!("wrong_code"))
        );
        let next = totp(&secret, 1);
        let (status, _) = send(
            app(pool),
            "POST",
            sessions,
            None,
            sign_in(PASSWORD, Some(&next)),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let (status, _) = send(
            app(pool),
            "POST",
            sessions,
            None,
            sign_in(PASSWORD, Some(&codes[0])),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let (status, _) = send(
            app(pool),
            "POST",
            sessions,
            None,
            sign_in(PASSWORD, Some(&codes[0])),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _) = send(
            app(pool),
            "POST",
            "/api/v1/me/two-factor/off",
            Some(&token),
            Some(json!({ "code": codes[1] })),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(app(pool), "POST", sessions, None, sign_in(PASSWORD, None)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    #[tokio::test]
    async fn members_share_a_file_in_a_channel_and_outsiders_cannot_get_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let library = Library::in_memory().unwrap();
        let app = || router(AppState::new(pool.clone(), library.clone()));
        let channels = format!("/api/v1/organizations/{}/channels", team.organization);
        let (_, list) = send(app(), "GET", &channels, Some(&team.member), None).await;
        let general = list
            .as_array()
            .unwrap()
            .iter()
            .find(|channel| channel["general"] == true)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();

        let request = Request::post(format!(
            "/api/v1/channels/{general}/files?name=chapters%2Fproofs%20%C3%A9.pdf"
        ))
        .header("authorization", format!("Bearer {}", team.member))
        .header("content-type", "application/pdf")
        .body(Body::from(&b"%PDF-1.7 proofs"[..]))
        .unwrap();
        let response = app().oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::CREATED);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let message: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(message["text"], "proofs é.pdf");
        assert_eq!(message["file"]["name"], "proofs é.pdf");
        assert_eq!(message["file"]["media_type"], "application/pdf");
        assert_eq!(message["file"]["size"], 15);
        let file = format!(
            "/api/v1/chat-files/{}",
            message["file"]["id"].as_str().unwrap()
        );
        let request = Request::get(&file)
            .header("authorization", format!("Bearer {}", team.administrator))
            .body(Body::empty())
            .unwrap();
        let response = app().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "application/pdf");
        assert_eq!(
            response.headers()["content-disposition"],
            "attachment; filename*=UTF-8''proofs%20%C3%A9.pdf"
        );
        assert_eq!(
            response.into_body().collect().await.unwrap().to_bytes(),
            &b"%PDF-1.7 proofs"[..]
        );
        let (status, _) = send(app(), "GET", &file, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let unnamed = format!("/api/v1/channels/{general}/files?name=%20");
        let (status, _) = send(app(), "POST", &unnamed, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn a_chat_mention_shows_only_to_clients_that_ask_for_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        sqlx::query("UPDATE users SET name = 'Ann' WHERE email = 'ann@example.com'")
            .execute(pool)
            .await
            .unwrap();
        let (_, channel) = send(
            app(pool),
            "POST",
            &format!("/api/v1/organizations/{}/channels", team.organization),
            Some(&team.member),
            Some(json!({ "name": "proofs" })),
        )
        .await;
        let id = channel["id"].as_str().unwrap();

        let (status, _) = send(
            app(pool),
            "POST",
            &format!("/api/v1/channels/{id}/messages"),
            Some(&team.member),
            Some(json!({ "text": "@Ann the proofs are ready." })),
        )
        .await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(inbox_of(pool, &team.administrator).await, json!([]));
        let (status, inbox) = send(
            app(pool),
            "GET",
            "/api/v1/notifications?chat=true",
            Some(&team.administrator),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(inbox[0]["kind"], "chat_mentioned");
        assert_eq!(inbox[0]["chat"]["channel_name"], "proofs");
        assert_eq!(inbox[0]["excerpt"], "@Ann the proofs are ready.");
        assert_eq!(inbox.as_array().unwrap().len(), 1);
        let (_, own) = send(
            app(pool),
            "GET",
            "/api/v1/notifications?chat=true",
            Some(&team.member),
            None,
        )
        .await;
        assert_eq!(own, json!([]));
    }

    #[tokio::test]
    async fn a_reply_in_the_chat_tells_the_persons_of_the_thread() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let (_, channel) = send(
            app(pool),
            "POST",
            &format!("/api/v1/organizations/{}/channels", team.organization),
            Some(&team.member),
            Some(json!({ "name": "proofs" })),
        )
        .await;
        let path = format!(
            "/api/v1/channels/{}/messages",
            channel["id"].as_str().unwrap()
        );
        let say = |token: String, body: Value| {
            let path = path.clone();
            async move {
                send(app(pool), "POST", &path, Some(&token), Some(body))
                    .await
                    .1
            }
        };
        let chat_inbox = |token: String| async move {
            let path = "/api/v1/notifications?chat=true";
            send(app(pool), "GET", path, Some(&token), None).await.1
        };
        let question = say(team.member.clone(), json!({ "text": "Which paper?" })).await;

        let answer = json!({ "text": "The cream one.", "reply_to": question["id"] });
        say(team.administrator.clone(), answer).await;

        let inbox = chat_inbox(team.member.clone()).await;
        assert_eq!(inbox.as_array().unwrap().len(), 1);
        assert_eq!(inbox[0]["kind"], "replied");
        assert_eq!(inbox[0]["excerpt"], "The cream one.");
        assert_eq!(inbox[0]["chat"]["thread"], question["id"]);
        assert_eq!(chat_inbox(team.administrator.clone()).await, json!([]));
    }

    #[tokio::test]
    async fn members_comment_on_a_task_and_its_author_hears_of_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let task = task(pool, &project, &team.member).await;
        let path = format!("/api/v1/tasks/{task}/comments");
        let say = |token: String, words: &'static str| {
            let path = path.clone();
            async move {
                let body = Some(json!({ "text": words }));
                send(app(pool), "POST", &path, Some(&token), body).await
            }
        };

        let (status, comment) = say(team.administrator.clone(), " Which spine width? ").await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(comment["text"], "Which spine width?");
        assert_eq!(comment["author_name"], "Someone");
        let (status, comments) = send(app(pool), "GET", &path, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(comments, json!([comment]));
        let tasks = format!("/api/v1/projects/{project}/tasks");
        let (_, tasks) = send(app(pool), "GET", &tasks, Some(&team.member), None).await;
        assert_eq!(tasks[0]["comment_count"], 1);

        let inbox = "/api/v1/notifications?tasks=true";
        let (_, told) = send(app(pool), "GET", inbox, Some(&team.member), None).await;
        assert_eq!(told.as_array().unwrap().len(), 1);
        assert_eq!(told[0]["kind"], "replied");
        assert_eq!(told[0]["excerpt"], "Which spine width?");
        assert_eq!(told[0]["task"]["task"], task);
        assert_eq!(inbox_of(pool, &team.member).await, json!([]));
        let (_, own) = send(app(pool), "GET", inbox, Some(&team.administrator), None).await;
        assert_eq!(own, json!([]));

        let (status, _) = say(team.member.clone(), "   ").await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = say(team.outsider.clone(), "Hello").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = send(app(pool), "GET", &path, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_given_task_shows_only_to_clients_that_ask_for_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let task = task(pool, &project, &team.member).await;
        let ann: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = 'ann@example.com'")
            .fetch_one(pool)
            .await
            .unwrap();

        for change in [
            json!({ "assignee_id": ann }),
            json!({ "state": "in_progress" }),
        ] {
            let (status, _) = send(
                app(pool),
                "PATCH",
                &format!("/api/v1/tasks/{task}"),
                Some(&team.member),
                Some(change),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
        }

        assert_eq!(inbox_of(pool, &team.administrator).await, json!([]));
        let path = "/api/v1/notifications?chat=true&tasks=true";
        let (status, inbox) = send(app(pool), "GET", path, Some(&team.administrator), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(inbox.as_array().unwrap().len(), 1);
        assert_eq!(inbox[0]["kind"], "task_assigned");
        assert_eq!(inbox[0]["task"]["task"], task);
        assert_eq!(inbox[0]["task"]["title"], "Proof the cover");
        assert_eq!(inbox[0]["task"]["project_name"], "Field Notes");
        let (_, own) = send(app(pool), "GET", path, Some(&team.member), None).await;
        assert_eq!(own, json!([]));

        let path = "/api/v1/tasks";
        let (status, assigned) =
            send(app(pool), "GET", path, Some(&team.administrator), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(assigned.as_array().unwrap().len(), 1);
        assert_eq!(assigned[0]["project_name"], "Field Notes");
        assert_eq!(assigned[0]["task"]["id"], task);
        let (_, own) = send(app(pool), "GET", path, Some(&team.member), None).await;
        assert_eq!(own, json!([]));
        let (status, _) = send(app(pool), "GET", path, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn members_list_and_make_chat_channels() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let channels = format!("/api/v1/organizations/{}/channels", team.organization);

        let (status, channel) = send(
            app(pool),
            "POST",
            &channels,
            Some(&team.member),
            Some(json!({ "name": "#proofs" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(channel["name"], "proofs");
        assert_eq!(channel["general"], false);
        let (status, _) = send(
            app(pool),
            "POST",
            &channels,
            Some(&team.member),
            Some(json!({ "name": "Proofs" })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        let (status, _) = send(
            app(pool),
            "POST",
            &channels,
            Some(&team.member),
            Some(json!({ "name": " " })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        let (status, list) = send(app(pool), "GET", &channels, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        let names: Vec<&str> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|channel| channel["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["general", "proofs"]);
        let (status, _) = send(app(pool), "GET", &channels, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn members_find_a_ticket_or_a_task_by_its_number() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let (_, main) = document(pool, &project, &team.member, "main.typ").await;
        let main = main["id"].as_str().unwrap().to_owned();
        let new = json!({
            "anchor": { "start": [1], "end": [2], "quote": "fourtwelve" },
            "text": "Which number?"
        });
        let (_, ticket) = send(
            app(pool),
            "POST",
            &format!("/api/v1/documents/{main}/tickets"),
            Some(&team.member),
            Some(new),
        )
        .await;
        let number = ticket["number"].as_i64().unwrap();
        let path = format!(
            "/api/v1/organizations/{}/numbers/{number}",
            team.organization
        );

        let (status, found) = send(app(pool), "GET", &path, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(found["number"], number);
        assert_eq!(found["target"]["ticket"]["path"], "main.typ");
        assert_eq!(found["backlinks"], json!([]));
        let (status, _) = send(app(pool), "GET", &path, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let missing = format!("/api/v1/organizations/{}/numbers/999", team.organization);
        let (status, _) = send(app(pool), "GET", &missing, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    async fn inbox_of(pool: &PgPool, token: &str) -> Value {
        let (status, inbox) =
            send(app(pool), "GET", "/api/v1/notifications", Some(token), None).await;
        assert_eq!(status, StatusCode::OK);
        inbox
    }

    async fn mark_read(pool: &PgPool, token: &str, request: Value) -> StatusCode {
        send(
            app(pool),
            "POST",
            "/api/v1/notifications/read",
            Some(token),
            Some(request),
        )
        .await
        .0
    }

    #[tokio::test]
    async fn members_save_revisions_and_read_the_text_at_a_revision() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let (_, main) = document(pool, &project, &team.member, "main.typ").await;
        let main = main["id"].as_str().unwrap().to_owned();
        let revisions = format!("/api/v1/projects/{project}/revisions");

        let (status, _) = send(
            app(pool),
            "POST",
            &revisions,
            Some(&team.outsider),
            Some(json!({ "message": "First proofs" })),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, revision) = send(
            app(pool),
            "POST",
            &revisions,
            Some(&team.member),
            Some(json!({ "message": "First proofs" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(revision["message"], "First proofs");
        let id = revision["id"].as_str().unwrap().to_owned();

        let (status, list) = send(app(pool), "GET", &revisions, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list, json!([revision]));
        let (status, text) = send(
            app(pool),
            "GET",
            &format!("/api/v1/revisions/{id}/documents/{main}"),
            Some(&team.member),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(text["text"], "");
        let (status, _) = send(
            app(pool),
            "GET",
            &format!("/api/v1/revisions/{id}/documents/{main}"),
            Some(&team.outsider),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn members_read_the_edit_history_of_a_document() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let (_, main) = document(pool, &project, &team.member, "main.typ").await;
        let main = main["id"].as_str().unwrap().to_owned();
        let edits = format!("/api/v1/documents/{main}/edits");

        let (status, list) = send(app(pool), "GET", &edits, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list, json!([]));
        let (status, text) = send(
            app(pool),
            "GET",
            &format!("{edits}/0"),
            Some(&team.member),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(text["text"], "");
        for path in [edits.clone(), format!("{edits}/0")] {
            let (status, _) = send(app(pool), "GET", &path, Some(&team.outsider), None).await;
            assert_eq!(status, StatusCode::NOT_FOUND);
        }
    }

    #[tokio::test]
    async fn the_openapi_description_contains_the_ticket_routes() {
        let (_, body) = get("/api/v1/openapi.json").await;

        for (path, method) in [
            ("/api/v1/documents/{id}/edits", "get"),
            ("/api/v1/documents/{id}/edits/{sequence}", "get"),
            ("/api/v1/projects/{id}/revisions", "get"),
            ("/api/v1/projects/{id}/revisions", "post"),
            ("/api/v1/revisions/{id}/documents/{document}", "get"),
            ("/api/v1/documents/{id}/tickets", "get"),
            ("/api/v1/documents/{id}/tickets", "post"),
            ("/api/v1/projects/{id}/tickets", "get"),
            ("/api/v1/tickets/{id}", "patch"),
            ("/api/v1/tickets/{id}/comments", "post"),
            ("/api/v1/organizations/{id}/members", "get"),
            ("/api/v1/notifications", "get"),
            ("/api/v1/notifications/read", "post"),
            ("/api/v1/organizations/{id}/numbers/{number}", "get"),
            ("/api/v1/organizations/{id}/channels", "get"),
            ("/api/v1/organizations/{id}/channels", "post"),
            ("/api/v1/organizations/{id}/direct-channels", "post"),
            ("/api/v1/channels/{id}/members", "post"),
            ("/api/v1/channels/{id}/messages", "post"),
            ("/api/v1/channels/{id}/members/{user}", "delete"),
            ("/api/v1/channels/{id}/files", "post"),
            ("/api/v1/chat-files/{id}", "get"),
            ("/api/v1/me/two-factor/setup", "post"),
            ("/api/v1/me/two-factor", "post"),
            ("/api/v1/me/two-factor/off", "post"),
        ] {
            assert!(body["paths"][path][method].is_object(), "{method} {path}");
        }
    }

    async fn document(
        pool: &PgPool,
        project: &str,
        token: &str,
        path: &str,
    ) -> (StatusCode, Value) {
        send(
            app(pool),
            "POST",
            &format!("/api/v1/projects/{project}/documents"),
            Some(token),
            Some(json!({ "path": path })),
        )
        .await
    }

    #[tokio::test]
    async fn members_make_and_list_the_documents_of_a_project() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;

        let (status, main) = document(pool, &project, &team.member, "main.typ").await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(main["path"], "main.typ");
        assert_eq!(main["project_id"], project);
        let (status, _) = document(pool, &project, &team.administrator, "chapters/one.typ").await;
        assert_eq!(status, StatusCode::CREATED);

        let (status, documents) = send(
            app(pool),
            "GET",
            &format!("/api/v1/projects/{project}/documents"),
            Some(&team.member),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let paths: Vec<&str> = documents
            .as_array()
            .unwrap()
            .iter()
            .map(|document| document["path"].as_str().unwrap())
            .collect();
        assert_eq!(paths, ["chapters/one.typ", "main.typ"]);
    }

    #[tokio::test]
    async fn a_document_needs_a_member_and_a_valid_unused_path() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        document(pool, &project, &team.member, "main.typ").await;

        let (status, body) = document(pool, &project, &team.member, "main.typ").await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body["code"], "conflict");
        let (status, body) = document(pool, &project, &team.member, "../main.typ").await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["code"], "invalid_request");
        let (status, _) = document(pool, &project, &team.outsider, "notes.typ").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn the_openapi_description_contains_the_document_routes() {
        let (_, body) = get("/api/v1/openapi.json").await;

        for method in ["get", "post"] {
            assert!(
                body["paths"]["/api/v1/projects/{id}/documents"][method].is_object(),
                "{method}"
            );
        }
    }

    const PDF: &[u8] = include_bytes!("../../presswork-ocr/fixtures/typst.pdf");

    async fn upload(router: Router, edition: &str, token: &str, file: &'static [u8]) -> StatusCode {
        let request = Request::put(format!("/api/v1/editions/{edition}/file"))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/pdf")
            .body(Body::from(file))
            .unwrap();
        router.oneshot(request).await.unwrap().status()
    }

    async fn download(router: Router, edition: &str, token: &str) -> (StatusCode, Bytes) {
        let request = Request::get(format!("/api/v1/editions/{edition}/file"))
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        let response = router.oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, bytes)
    }

    async fn put_file(
        router: Router,
        project: &str,
        path: &str,
        token: &str,
    ) -> (StatusCode, Value) {
        let request = Request::put(format!("/api/v1/projects/{project}/files?path={path}"))
            .header("authorization", format!("Bearer {token}"))
            .body(Body::from(PDF))
            .unwrap();
        let (status, _, bytes) = open_page(router, request).await;
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }

    #[tokio::test]
    async fn an_administrator_publishes_a_package_for_the_members() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let library = Library::in_memory().unwrap();
        let app = || router(AppState::new(pool.clone(), library.clone()));
        let packages = format!("/api/v1/organizations/{}/packages", team.organization);
        let archive = {
            let folder = tempfile::tempdir().unwrap();
            let manifest =
                "[package]\nname = \"paper\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n";
            std::fs::write(folder.path().join("typst.toml"), manifest).unwrap();
            std::fs::write(folder.path().join("lib.typ"), "").unwrap();
            Bytes::from(presswork_package::pack(folder.path()).unwrap().1)
        };
        let request = |method: &str, path: &str, token: &str, body: Bytes| {
            Request::builder()
                .method(method)
                .uri(path)
                .header("authorization", format!("Bearer {token}"))
                .body(Body::from(body))
                .unwrap()
        };
        let publish = |token: &str| request("POST", &packages, token, archive.clone());

        let (status, _, _) = open_page(app(), publish(&team.member)).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _, _) = open_page(app(), publish(&team.outsider)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _, body) = open_page(app(), publish(&team.administrator)).await;
        assert_eq!(status, StatusCode::CREATED);
        let package: Value = serde_json::from_slice(&body).unwrap();

        let (status, listed) = send(app(), "GET", &packages, Some(&team.member), None).await;
        assert_eq!((status, listed), (StatusCode::OK, json!([package])));
        let (status, _) = send(app(), "GET", &packages, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let one = format!("/api/v1/packages/{}", package["id"].as_str().unwrap());
        let get = |token: &str| request("GET", &one, token, Bytes::new());
        let (status, _, bytes) = open_page(app(), get(&team.member)).await;
        assert_eq!((status, bytes), (StatusCode::OK, archive.clone()));
        let (status, _, _) = open_page(app(), get(&team.outsider)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let draft = format!("{one}/draft");
        let (status, _) = send(app(), "POST", &draft, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, made) = send(app(), "POST", &draft, Some(&team.administrator), None).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        let (status, _) = send(app(), "POST", &draft, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, opened) = send(app(), "POST", &draft, Some(&team.member), None).await;
        assert_eq!((status, opened), (StatusCode::OK, made));

        let (status, _) = send(app(), "DELETE", &one, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = send(app(), "DELETE", &one, Some(&team.administrator), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _, _) = open_page(app(), get(&team.member)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn members_keep_images_and_fonts_in_a_project() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let library = Library::in_memory().unwrap();
        let app = || router(AppState::new(pool.clone(), library.clone()));
        let files = format!("/api/v1/projects/{project}/files");

        let (status, first) = put_file(app(), &project, "images/map.png", &team.member).await;
        assert_eq!(status, StatusCode::CREATED, "{first}");
        assert_eq!(first["path"], "images/map.png");
        assert_eq!(first["size"], PDF.len());
        assert_eq!(first["sha256"].as_str().unwrap().len(), 64);
        let (_, second) = put_file(app(), &project, "images/map.png", &team.member).await;
        assert_ne!(first["id"], second["id"], "a new content has a new ID");

        let (status, listed) = send(app(), "GET", &files, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(listed, json!([second]));

        let one = format!("/api/v1/project-files/{}", second["id"].as_str().unwrap());
        let get = |token: &str| {
            Request::get(&one)
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap()
        };
        let (status, _, bytes) = open_page(app(), get(&team.member)).await;
        assert_eq!((status, bytes.as_ref()), (StatusCode::OK, PDF));
        let (status, _, _) = open_page(app(), get(&team.outsider)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let change = json!({ "path": "images/plan.png" });
        let (status, moved) = send(app(), "PATCH", &one, Some(&team.member), Some(change)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(moved["path"], "images/plan.png");
        let (status, _) = send(app(), "DELETE", &one, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, listed) = send(app(), "GET", &files, Some(&team.member), None).await;
        assert_eq!(listed, json!([]));
    }

    #[tokio::test]
    async fn a_document_and_a_file_cannot_have_the_same_path() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        document(pool, &project, &team.member, "main.typ").await;

        let (status, _) = put_file(app(pool), &project, "Main.typ", &team.member).await;
        assert_eq!(status, StatusCode::CONFLICT);
        let (status, _) = put_file(app(pool), &project, "../map.png", &team.member).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = put_file(app(pool), &project, "map.png", &team.member).await;
        assert_eq!(status, StatusCode::CREATED);
        let (status, _) = document(pool, &project, &team.member, "map.png").await;
        assert_eq!(status, StatusCode::CONFLICT);
        let (status, _) = put_file(app(pool), &project, "map.png", &team.outsider).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn members_rename_and_delete_a_document() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        document(pool, &project, &team.member, "main.typ").await;
        let (_, one) = document(pool, &project, &team.member, "one.typ").await;
        let address = format!("/api/v1/documents/{}", one["id"].as_str().unwrap());
        let member = Some(team.member.as_str());
        let path = |path: &str| Some(json!({ "path": path }));

        let (status, _) = send(app(pool), "PATCH", &address, member, path("main.typ")).await;
        assert_eq!(status, StatusCode::CONFLICT);
        let (status, moved) = send(
            app(pool),
            "PATCH",
            &address,
            member,
            path("chapters/one.typ"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(moved["id"], one["id"]);
        assert_eq!(moved["path"], "chapters/one.typ");
        let outsider = Some(team.outsider.as_str());
        let (status, _) = send(app(pool), "DELETE", &address, outsider, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let (status, _) = send(app(pool), "DELETE", &address, member, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(app(pool), "DELETE", &address, member, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let list = format!("/api/v1/projects/{project}/documents");
        let (_, listed) = send(app(pool), "GET", &list, member, None).await;
        assert_eq!(listed.as_array().map(Vec::len), Some(1));
        let (status, _) = document(pool, &project, &team.member, "chapters/one.typ").await;
        assert_eq!(status, StatusCode::CREATED, "the path is free again");
    }

    #[tokio::test]
    async fn members_get_the_file_of_an_edition_and_outsiders_do_not() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let library = Library::in_memory().unwrap();
        let app = || router(AppState::new(pool.clone(), library.clone()));
        let works = format!("/api/v1/organizations/{}/works", team.organization);
        let new = json!({ "key": "field-notes", "title": "Field Notes" });
        let (_, work) = send(app(), "POST", &works, Some(&team.member), Some(new)).await;
        let edition = work["editions"][0]["id"].as_str().unwrap();

        let (status, _) = download(app(), edition, &team.member).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "the edition has no file");
        upload(app(), edition, &team.member, PDF).await;
        let (status, bytes) = download(app(), edition, &team.member).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(bytes.as_ref(), PDF);
        let (status, _) = download(app(), edition, &team.outsider).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn members_add_works_and_find_the_pages_of_their_files() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let library = Library::in_memory().unwrap();
        let app = || router(AppState::new(pool.clone(), library.clone()));
        let works = format!("/api/v1/organizations/{}/works", team.organization);

        let (status, work) = send(
            app(),
            "POST",
            &works,
            Some(&team.member),
            Some(json!({
                "key": "field-notes",
                "title": "Field Notes",
                "creators": ["Gutenberg, Johannes"],
                "edition": { "year": 1455 }
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(work["editions"][0]["file"], Value::Null);
        assert_eq!(work["editions"][0]["standard"], true);
        let edition = work["editions"][0]["id"].as_str().unwrap();
        assert_eq!(
            upload(app(), edition, &team.member, PDF).await,
            StatusCode::ACCEPTED
        );
        let (_, listed) = send(app(), "GET", &works, Some(&team.member), None).await;
        assert_eq!(listed[0]["editions"][0]["file"]["state"], "reading");
        let state = AppState::new(pool.clone(), library.clone());
        while crate::jobs::run_one(&state).await.unwrap() {}

        let (status, listed) = send(app(), "GET", &works, Some(&team.administrator), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(listed[0]["key"], "field-notes");
        assert_eq!(listed[0]["editions"][0]["file"]["pages"], 2);
        assert_eq!(listed[0]["editions"][0]["file"]["state"], "ready");
        let (status, hits) = send(
            app(),
            "GET",
            &format!(
                "/api/v1/organizations/{}/library/search?q=fine%20grain",
                team.organization
            ),
            Some(&team.member),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(hits[0]["key"], "field-notes");
        assert_eq!(hits[0]["page"], 1);
        assert_eq!(hits[0]["edition_id"], edition);
        assert_eq!(hits[0]["standard"], true);
        assert_eq!(hits[0]["label"], "1");

        let (status, corrected) = send(
            app(),
            "PUT",
            &format!("/api/v1/editions/{edition}/page-map"),
            Some(&team.member),
            Some(
                json!({ "corrections": [{ "first_page": 1, "style": "upper_roman", "start": 4 }] }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            corrected["editions"][0]["corrections"][0]["style"],
            "upper_roman"
        );
        let (_, hits) = send(
            app(),
            "GET",
            &format!(
                "/api/v1/organizations/{}/library/search?q=fine%20grain",
                team.organization
            ),
            Some(&team.member),
            None,
        )
        .await;
        assert_eq!(hits[0]["label"], "IV");
        let (status, _) = send(
            app(),
            "PUT",
            &format!("/api/v1/editions/{edition}/page-map"),
            Some(&team.outsider),
            Some(json!({ "corrections": [] })),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    async fn new_edition(pool: &PgPool, team: &Team) -> String {
        let (status, work) = send(
            app(pool),
            "POST",
            &format!("/api/v1/organizations/{}/works", team.organization),
            Some(&team.member),
            Some(json!({ "key": "field-notes", "title": "Field Notes" })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        work["editions"][0]["id"].as_str().unwrap().to_owned()
    }

    #[tokio::test]
    async fn a_member_makes_changes_and_deletes_an_annotation() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let edition = new_edition(pool, &team).await;
        let list = format!("/api/v1/editions/{edition}/annotations");
        let note = |page: u32| {
            json!({
                "page": page,
                "areas": [{ "x": 10.0, "y": 20.0, "width": 80.0, "height": 12.0 }],
                "quote": "Good paper",
                "note": "Check this.",
                "shared": false
            })
        };

        let (status, made) =
            send(app(pool), "POST", &list, Some(&team.member), Some(note(1))).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(made["own"], true);
        let (status, _) = send(app(pool), "POST", &list, Some(&team.member), Some(note(0))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = send(
            app(pool),
            "POST",
            &list,
            Some(&team.outsider),
            Some(note(1)),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (_, seen) = send(app(pool), "GET", &list, Some(&team.administrator), None).await;
        assert_eq!(seen, json!([]));

        let one = format!("/api/v1/annotations/{}", made["id"].as_str().unwrap());
        let shared = json!({ "shared": true });
        let (status, _) = send(
            app(pool),
            "PATCH",
            &one,
            Some(&team.administrator),
            Some(shared.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, changed) =
            send(app(pool), "PATCH", &one, Some(&team.member), Some(shared)).await;
        assert_eq!((status, &changed["shared"]), (StatusCode::OK, &json!(true)));
        let long = json!({ "note": "a".repeat(4_001) });
        let (status, _) = send(app(pool), "PATCH", &one, Some(&team.member), Some(long)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (_, seen) = send(app(pool), "GET", &list, Some(&team.administrator), None).await;
        assert_eq!(seen[0]["note"], "Check this.");
        assert_eq!(seen[0]["own"], false);

        let (status, _) = send(app(pool), "DELETE", &one, Some(&team.administrator), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = send(app(pool), "DELETE", &one, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }

    fn page_note(shared: bool) -> Value {
        json!({
            "page": 3,
            "areas": [{ "x": 10.0, "y": 20.0, "width": 80.0, "height": 12.0 }],
            "quote": "Good paper",
            "note": "Check this.",
            "shared": shared
        })
    }

    #[tokio::test]
    async fn a_shared_annotation_gets_replies_and_each_person_deletes_only_its_own() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let edition = new_edition(pool, &team).await;
        let list = format!("/api/v1/editions/{edition}/annotations");
        let (_, made) = send(
            app(pool),
            "POST",
            &list,
            Some(&team.member),
            Some(page_note(true)),
        )
        .await;
        let replies = format!(
            "/api/v1/annotations/{}/replies",
            made["id"].as_str().unwrap()
        );
        let text = |text: &str| Some(json!({ "text": text }));

        let (status, answered) = send(
            app(pool),
            "POST",
            &replies,
            Some(&team.administrator),
            text(" Which paper? "),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(answered["replies"][0]["text"], "Which paper?");
        assert_eq!(answered["replies"][0]["own"], true);
        let (_, answered) = send(
            app(pool),
            "POST",
            &replies,
            Some(&team.member),
            text("The thick one."),
        )
        .await;
        assert_eq!(answered["replies"][0]["own"], false);
        assert_eq!(answered["replies"][1]["text"], "The thick one.");
        for (person, words, expected) in [
            (&team.outsider, "Good.".to_owned(), StatusCode::NOT_FOUND),
            (&team.member, "  ".to_owned(), StatusCode::BAD_REQUEST),
            (&team.member, "a".repeat(4_001), StatusCode::BAD_REQUEST),
        ] {
            let (status, _) = send(app(pool), "POST", &replies, Some(person), text(&words)).await;
            assert_eq!(status, expected);
        }

        let first = answered["replies"][0]["id"].as_str().unwrap();
        let one = format!("{replies}/{first}");
        let (status, _) = send(app(pool), "DELETE", &one, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, left) = send(app(pool), "DELETE", &one, Some(&team.administrator), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(left["replies"].as_array().unwrap().len(), 1);
        let (_, seen) = send(app(pool), "GET", &list, Some(&team.administrator), None).await;
        assert_eq!(seen[0]["replies"][0]["text"], "The thick one.");
    }

    #[tokio::test]
    async fn a_private_annotation_gets_replies_only_from_its_author() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let edition = new_edition(pool, &team).await;
        let list = format!("/api/v1/editions/{edition}/annotations");
        let (_, made) = send(
            app(pool),
            "POST",
            &list,
            Some(&team.member),
            Some(page_note(false)),
        )
        .await;
        let replies = format!(
            "/api/v1/annotations/{}/replies",
            made["id"].as_str().unwrap()
        );
        let text = Some(json!({ "text": "Also on page 9." }));

        let (other, _) = send(
            app(pool),
            "POST",
            &replies,
            Some(&team.administrator),
            text.clone(),
        )
        .await;
        let (author, _) = send(app(pool), "POST", &replies, Some(&team.member), text).await;

        assert_eq!(other, StatusCode::NOT_FOUND);
        assert_eq!(author, StatusCode::CREATED);
    }

    #[tokio::test]
    async fn a_reply_comes_to_the_inbox_of_the_author_of_the_annotation() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let edition = new_edition(pool, &team).await;
        let list = format!("/api/v1/editions/{edition}/annotations");
        let (_, made) = send(
            app(pool),
            "POST",
            &list,
            Some(&team.member),
            Some(page_note(true)),
        )
        .await;
        let id = made["id"].as_str().unwrap();
        let replies = format!("/api/v1/annotations/{id}/replies");
        let text = Some(json!({ "text": "Which paper?" }));
        send(app(pool), "POST", &replies, Some(&team.administrator), text).await;

        let new = "/api/v1/notifications?library=true";
        let (_, inbox) = send(app(pool), "GET", new, Some(&team.member), None).await;
        let (_, own) = send(app(pool), "GET", new, Some(&team.administrator), None).await;
        let old = "/api/v1/notifications?chat=true&tasks=true&proofs=true";
        let (_, older) = send(app(pool), "GET", old, Some(&team.member), None).await;

        assert_eq!(inbox[0]["kind"], "replied");
        assert_eq!(inbox[0]["excerpt"], "Which paper?");
        assert_eq!(inbox[0]["annotation"]["annotation"], id);
        assert_eq!(inbox[0]["annotation"]["edition"], edition);
        assert_eq!(inbox[0]["annotation"]["title"], "Field Notes");
        assert_eq!(inbox[0]["annotation"]["page"], 3);
        assert_eq!(own, json!([]));
        assert_eq!(older, json!([]));
        let mail = summary(pool).await;
        assert!(
            mail.contains("wrote a reply to a note in the library. \"Field Notes\", page 3"),
            "{mail}"
        );

        let private = Some(json!({ "shared": false }));
        let one = format!("/api/v1/annotations/{id}");
        send(app(pool), "PATCH", &one, Some(&team.member), private).await;
        let (_, inbox) = send(app(pool), "GET", new, Some(&team.member), None).await;
        assert_eq!(inbox.as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn the_members_hear_of_each_change_to_the_shared_annotations() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let edition = new_edition(pool, &team).await;
        let state = AppState::new(pool.clone(), Library::in_memory().unwrap());
        let mut inbox = inbox_of_the_administrator(&state, &team).await;
        let app = || router(state.clone());
        let list = format!("/api/v1/editions/{edition}/annotations");
        let private = Some(page_note(false));

        let (_, made) = send(app(), "POST", &list, Some(&team.member), private).await;
        assert!(inbox.try_recv().is_err());

        let one = format!("/api/v1/annotations/{}", made["id"].as_str().unwrap());
        let share = |shared: bool| Some(json!({ "shared": shared }));
        let replies = format!("{one}/replies");
        let text = Some(json!({ "text": "Which paper?" }));
        let told = presswork_api::live::ServerMessage::AnnotationsChanged {
            edition: edition.parse().unwrap(),
        };
        for (step, method, path, body) in [
            ("share", "PATCH", &one, share(true)),
            ("reply", "POST", &replies, text),
            ("make private", "PATCH", &one, share(false)),
            ("share again", "PATCH", &one, share(true)),
            ("delete", "DELETE", &one, None),
        ] {
            send(app(), method, path, Some(&team.member), body).await;

            let sent = inbox.try_recv();
            assert!(
                matches!(&sent, Ok(crate::hub::Outgoing::Message(message)) if *message == told),
                "{step}"
            );
            assert!(inbox.try_recv().is_err(), "{step}");
        }
    }

    #[tokio::test]
    async fn the_members_correct_the_recognized_text_of_an_edition() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let edition = new_edition(pool, &team).await;
        let state = AppState::new(pool.clone(), Library::in_memory().unwrap());
        let mut inbox = inbox_of_the_administrator(&state, &team).await;
        let app = || router(state.clone());
        let list = format!("/api/v1/editions/{edition}/text-fixes");
        let fix = |start: u32, was: &str, words: Option<&str>| {
            Some(json!({ "page": 1, "start": start, "was": was, "words": words }))
        };

        let (status, _) = send(
            app(),
            "POST",
            &list,
            Some(&team.member),
            fix(4, "wiek", Some("wick")),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "the edition has no file");
        let edition: Uuid = edition.parse().unwrap();
        let (organization, work) = library::edition_owner(pool, edition)
            .await
            .unwrap()
            .unwrap();
        let member = sessions::identify(pool, &team.member)
            .await
            .unwrap()
            .unwrap();
        let scan = presswork_ocr::testing::pdf(&[String::new()]);
        state
            .library
            .add_file(
                pool,
                (organization, work, edition),
                member.user_id,
                scan.into(),
            )
            .await
            .unwrap();
        while inbox.try_recv().is_ok() {}

        for (token, body, answer) in [
            (
                &team.member,
                fix(4, "wiek", Some("wick")),
                StatusCode::NO_CONTENT,
            ),
            (
                &team.member,
                fix(12, "", Some("wick")),
                StatusCode::BAD_REQUEST,
            ),
            (&team.outsider, fix(12, "wax", None), StatusCode::NOT_FOUND),
        ] {
            let (status, _) = send(app(), "POST", &list, Some(token), body).await;
            assert_eq!(status, answer);
        }

        let told = presswork_api::live::ServerMessage::TextFixesChanged { edition };
        let sent = inbox.try_recv();
        assert!(
            matches!(&sent, Ok(crate::hub::Outgoing::Message(message)) if *message == told),
            "{sent:?}"
        );
        let (_, seen) = send(app(), "GET", &list, Some(&team.administrator), None).await;
        assert_eq!(seen.as_array().unwrap().len(), 1);
        assert_eq!(seen[0]["words"], "wick");
        assert_eq!(seen[0]["author_name"], "Someone");
        let (status, _) = send(app(), "GET", &list, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        send(
            app(),
            "POST",
            &list,
            Some(&team.administrator),
            fix(4, "wiek", None),
        )
        .await;
        let (_, seen) = send(app(), "GET", &list, Some(&team.member), None).await;
        assert_eq!(seen, json!([]));
    }

    #[tokio::test]
    async fn a_person_who_left_does_not_change_an_annotation() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let edition = new_edition(pool, &team).await;
        let list = format!("/api/v1/editions/{edition}/annotations");
        let note = json!({
            "page": 1,
            "areas": [{ "x": 10.0, "y": 20.0, "width": 80.0, "height": 12.0 }],
            "quote": "Good paper",
            "note": "Check this.",
            "shared": true
        });
        let (_, made) = send(app(pool), "POST", &list, Some(&team.member), Some(note)).await;
        let one = format!("/api/v1/annotations/{}", made["id"].as_str().unwrap());
        sqlx::query("DELETE FROM memberships WHERE role = $1")
            .bind(Role::Member.as_str())
            .execute(pool)
            .await
            .unwrap();

        let change = json!({ "note": "Wrong." });
        let (status, _) = send(app(pool), "PATCH", &one, Some(&team.member), Some(change)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = send(app(pool), "DELETE", &one, Some(&team.member), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let (_, seen) = send(app(pool), "GET", &list, Some(&team.administrator), None).await;
        assert_eq!(seen[0]["note"], "Check this.");
    }

    #[tokio::test]
    async fn only_members_compare_quotations_with_the_library() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        new_edition(pool, &team).await;
        let path = format!(
            "/api/v1/organizations/{}/library/quotations",
            team.organization
        );
        let quotation =
            |text: &str| json!({ "key": "field-notes", "citation": "p. 1", "text": text });

        let (status, checks) = send(
            app(pool),
            "POST",
            &path,
            Some(&team.member),
            Some(json!([quotation("Good paper")])),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(checks[0]["state"], "no_text");
        for wrong in [
            json!([quotation(&"a".repeat(10_001))]),
            Value::Array(vec![quotation("a"); 1_001]),
        ] {
            let (status, _) = send(app(pool), "POST", &path, Some(&team.member), Some(wrong)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }
        let (status, _) = send(
            app(pool),
            "POST",
            &path,
            Some(&team.outsider),
            Some(json!([])),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn only_administrators_change_the_house_style() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let path = format!("/api/v1/organizations/{}/house-style", team.organization);
        let rules = json!({ "text": "[[rule]]\ntext = \"colour\"\n" });

        let (status, _) = send(
            app(pool),
            "PUT",
            &path,
            Some(&team.member),
            Some(rules.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, saved) = send(
            app(pool),
            "PUT",
            &path,
            Some(&team.administrator),
            Some(rules.clone()),
        )
        .await;
        assert_eq!((status, &saved["text"]), (StatusCode::OK, &rules["text"]));
        let (status, _) = send(
            app(pool),
            "PUT",
            &path,
            Some(&team.administrator),
            Some(json!({ "text": "[[rule]]\npattern = \"(\"\n" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (_, read) = send(app(pool), "GET", &path, Some(&team.member), None).await;
        assert_eq!(read["text"], rules["text"]);
        let (status, _) = send(app(pool), "GET", &path, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn an_administrator_keeps_the_isbns_and_a_member_takes_one() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let project = project(pool, &team).await;
        let list = format!("/api/v1/organizations/{}/isbns", team.organization);
        let numbers = json!({ "text": "978-3-16-14841" });

        for (method, token, expected) in [
            ("GET", &team.member, StatusCode::FORBIDDEN),
            ("GET", &team.outsider, StatusCode::NOT_FOUND),
            ("POST", &team.member, StatusCode::FORBIDDEN),
        ] {
            let body = (method == "POST").then(|| numbers.clone());
            let (status, _) = send(app(pool), method, &list, Some(token), body).await;
            assert_eq!(status, expected);
        }
        let administrator = Some(team.administrator.as_str());
        let wrong = json!({ "text": "978-3-16-148410-1" });
        let (status, _) = send(app(pool), "POST", &list, administrator, Some(wrong)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (_, added) = send(app(pool), "POST", &list, administrator, Some(numbers)).await;
        assert_eq!(added, json!({ "added": 10, "known": 0 }));

        let book = format!("/api/v1/projects/{project}/isbns");
        let form = json!({ "form": "print" });
        let (_, taken) = send(app(pool), "POST", &book, Some(&team.member), Some(form)).await;
        assert_eq!(taken["book"]["title"], "Field Notes");
        let (_, own) = send(app(pool), "GET", &book, Some(&team.member), None).await;
        assert_eq!((&own["free"], &own["isbns"][0]), (&json!(9), &taken));
        let (status, _) = send(app(pool), "GET", &book, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let first = format!("{list}/9783161484100");
        let mark = json!({ "title": "Old Atlas", "form": "print" });
        let (status, _) = send(app(pool), "PUT", &first, administrator, Some(mark.clone())).await;
        assert_eq!(status, StatusCode::CONFLICT);
        let (status, _) = send(app(pool), "DELETE", &first, administrator, None).await;
        assert_eq!(status, StatusCode::CONFLICT);
        let free = format!("{first}/free");
        let (status, _) = send(app(pool), "POST", &free, administrator, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, marked) = send(app(pool), "PUT", &first, administrator, Some(mark)).await;
        assert_eq!(marked["book"]["title"], "Old Atlas");

        let activity = format!("/api/v1/organizations/{}/audit", team.organization);
        let (_, old) = send(app(pool), "GET", &activity, administrator, None).await;
        let all = format!("{activity}?isbns=true");
        let (_, new) = send(app(pool), "GET", &all, administrator, None).await;
        let actions: Vec<&str> = new
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|event| event["action"].as_str())
            .collect();
        assert!(!old.to_string().contains("isbn"));
        assert_eq!(
            actions,
            ["isbn_taken", "isbn_freed", "isbn_taken", "isbns_added"]
        );
    }

    #[tokio::test]
    async fn members_add_editions_and_select_the_standard_edition() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let (_, work) = send(
            app(pool),
            "POST",
            &format!("/api/v1/organizations/{}/works", team.organization),
            Some(&team.member),
            Some(json!({ "key": "war-and-peace", "title": "War and Peace" })),
        )
        .await;
        let id = work["id"].as_str().unwrap();

        let (status, edition) = send(
            app(pool),
            "POST",
            &format!("/api/v1/works/{id}/editions"),
            Some(&team.member),
            Some(json!({ "year": 1922, "language": "en", "translators": ["Maude, Louise"] })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(edition["standard"], false);
        let second = edition["id"].as_str().unwrap();
        let (status, changed) = send(
            app(pool),
            "POST",
            &format!("/api/v1/editions/{second}/standard"),
            Some(&team.member),
            None,
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(changed["editions"][0]["standard"], false);
        assert_eq!(changed["editions"][1]["standard"], true);
        assert_eq!(changed["editions"][1]["translators"][0], "Maude, Louise");
        let (status, _) = send(
            app(pool),
            "POST",
            &format!("/api/v1/editions/{second}/standard"),
            Some(&team.outsider),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = send(
            app(pool),
            "POST",
            &format!("/api/v1/works/{id}/editions"),
            Some(&team.member),
            Some(json!({ "year": 12_000 })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn the_library_refuses_wrong_works_files_and_persons() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let team = team(pool).await;
        let works = format!("/api/v1/organizations/{}/works", team.organization);
        let new = json!({ "key": "field-notes", "title": "Field Notes" });

        let (status, _) = send(
            app(pool),
            "POST",
            &works,
            Some(&team.member),
            Some(json!({ "key": "Field Notes", "title": "Field Notes" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, work) = send(
            app(pool),
            "POST",
            &works,
            Some(&team.member),
            Some(new.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let (status, _) = send(app(pool), "POST", &works, Some(&team.member), Some(new)).await;
        assert_eq!(status, StatusCode::CONFLICT);
        let id = work["editions"][0]["id"].as_str().unwrap();
        assert_eq!(
            upload(app(pool), id, &team.member, b"Good paper").await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            upload(app(pool), &Uuid::nil().to_string(), &team.member, PDF).await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            upload(app(pool), id, &team.outsider, PDF).await,
            StatusCode::NOT_FOUND
        );
        let (status, _) = send(app(pool), "GET", &works, Some(&team.outsider), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn the_openapi_description_contains_the_library_routes() {
        let (_, body) = get("/api/v1/openapi.json").await;

        for (path, method) in [
            ("/api/v1/organizations/{id}/works", "get"),
            ("/api/v1/organizations/{id}/works", "post"),
            ("/api/v1/works/{id}/editions", "post"),
            ("/api/v1/editions/{id}/standard", "post"),
            ("/api/v1/editions/{id}/file", "put"),
            ("/api/v1/editions/{id}/file", "get"),
            ("/api/v1/editions/{id}/page-map", "put"),
            ("/api/v1/organizations/{id}/library/search", "get"),
        ] {
            assert!(body["paths"][path][method].is_object(), "{path} {method}");
        }
    }

    #[tokio::test]
    async fn an_unknown_path_is_not_found() {
        let (status, _) = get("/api/v1/nothing").await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
