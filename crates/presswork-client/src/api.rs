use std::time::Duration;

use jiff::Timestamp;
use jiff::civil::Date;
use presswork_api::{
    AcceptInvite, AssignedTask, AssignedTicket, AuditEvent, ChecklistItemChange, Comment, Joined,
    NewChecklistItem, NewPassword, NewTaskTemplate, NewTasks, ResetRequest, Session, TaskTemplate,
};
use presswork_api::{AccessToken, CreatedAccessToken, NewAccessToken, PasswordChange};
use presswork_api::{AddedIsbns, IsbnList, IsbnMark, ListedIsbn, NewIsbns, ProjectIsbns, TakeIsbn};
use presswork_api::{Annotation, AnnotationChange, BookStatus, NewAnnotation};
use presswork_api::{
    ApiError, Document, EditStep, EditText, Edition, Membership, NewComment, NewDocument,
    NewEdition, NewProject, NewRevision, NewTask, NewTicket, NewWork, PageMap, PageRange, Project,
    ProjectChange, Revision, RevisionText, SearchHit, SignIn, SignedIn, Task, TaskChange, Ticket,
    TicketChange, Work,
};
use presswork_api::{
    Channel, CreatedInvite, Member, NewChannel, NewChannelMembers, NewChatMessage,
    NewDirectChannel, NewInvite, Notification, OrganizationMember, OrganizationOverview,
    PendingInvite, ReadNotifications, Reference, RoleChange,
};
use presswork_api::{
    ClaudeAccount, ClaudeLimit, ClaudePermit, ClaudeState, LiftedTable, TablePicture,
};
use presswork_api::{
    CreatedOrganization, FailedJob, Me, MeChange, NewOrganization, ResetLink, ServerOrganization,
    ServerOverview, ServerRoleChange, ServerUser,
};
use presswork_api::{
    CreatedProof, NewProof, PathChange, ProjectFile, Proof, ProofComment, RecoveryCodes,
    TwoFactorCode, TwoFactorSetup,
};
use presswork_api::{HouseStyleChange, HouseStyleText, Quotation, QuotationCheck};
use presswork_api::{IDEMPOTENCY_KEY, ProjectStage, StageChange, TeamPackage};
use presswork_api::{ItemState, ItemStateChange, RemovedItems};
use presswork_api::{NewPermissionRequest, PermissionAnswer, PermissionDecision, PermissionState};
use presswork_api::{NewRole, OrganizationRole, RoleEdit};
use presswork_api::{NewTextFix, TextFix};
use presswork_api::{NewWikiPage, WikiMatch, WikiPage, WikiPageChange};
use reqwest::header::CONTENT_TYPE;
use reqwest::{IntoUrl, RequestBuilder, Url};
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::live::{ClientError, server_base};
use crate::upload::upload;

const INVITE_PREFIX: &str = "pwi_";
const RESET_PREFIX: &str = "pwr_";
const USER_AGENT: &str = concat!("Presswork/", env!("CARGO_PKG_VERSION"));
const PDF: &str = "application/pdf";
const PNG: &str = "image/png";
const CONNECT_TIME: Duration = Duration::from_secs(15);
const READ_TIME: Duration = Duration::from_secs(30);

pub(crate) fn http_client() -> Result<reqwest::Client, ClientError> {
    Ok(builder().read_timeout(READ_TIME).build()?)
}

fn builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIME)
}

#[derive(Debug, Clone)]
pub struct Api {
    http: reqwest::Client,
    /// The time limit of `http` includes the time to send the file, so files go through a
    /// client without it.
    uploads: reqwest::Client,
    server: String,
    key: Option<Uuid>,
}

impl Api {
    pub fn new(server: &str) -> Result<Self, ClientError> {
        let server = server_base(server)?.to_owned();
        Ok(Self {
            http: http_client()?,
            uploads: builder().build()?,
            key: None,
            server,
        })
    }

    #[must_use]
    pub fn server(&self) -> &str {
        &self.server
    }

    /// Sends new items with this key. The server makes an item with the same key only one
    /// time, so a request without an answer can be sent again.
    #[must_use]
    pub fn once(&self, key: Uuid) -> Self {
        Self {
            key: Some(key),
            ..self.clone()
        }
    }

    pub async fn sign_in(
        &self,
        email: &str,
        password: &str,
        device: &str,
        code: Option<&str>,
    ) -> Result<SignedIn, ClientError> {
        let request = SignIn {
            email: email.to_owned(),
            password: password.to_owned(),
            device: device.to_owned(),
            code: code.map(str::to_owned),
        };
        answer(self.post(self.url("/api/v1/sessions")).json(&request)).await
    }

    pub async fn accept_invite(
        &self,
        token: &str,
        name: &str,
        password: &str,
        device: &str,
        code: Option<&str>,
    ) -> Result<Joined, ClientError> {
        let token = link_token(token, INVITE_PREFIX)?;
        let request = AcceptInvite {
            name: name.to_owned(),
            password: password.to_owned(),
            device: device.to_owned(),
            code: code.map(str::to_owned),
        };
        let path = format!("/api/v1/invites/{token}/accept");
        answer(self.post(self.url(&path)).json(&request)).await
    }

    pub async fn reset_password(&self, token: &str, password: &str) -> Result<(), ClientError> {
        let token = link_token(token, RESET_PREFIX)?;
        let request = NewPassword {
            password: password.to_owned(),
        };
        let path = format!("/api/v1/password-resets/{token}");
        nothing(self.post(self.url(&path)).json(&request)).await
    }

    pub async fn request_password_reset(&self, email: &str) -> Result<(), ClientError> {
        let request = ResetRequest {
            email: email.trim().to_owned(),
        };
        nothing(
            self.post(self.url("/api/v1/password-resets"))
                .json(&request),
        )
        .await
    }

    pub async fn sign_out(&self, token: &str) -> Result<(), ClientError> {
        let sessions = self.sessions(token).await?;
        let Some(current) = sessions.into_iter().find(|session| session.current) else {
            return Ok(());
        };
        self.end_session(token, current.id).await
    }

    pub async fn sessions(&self, token: &str) -> Result<Vec<Session>, ClientError> {
        answer(
            self.http
                .get(self.url("/api/v1/sessions"))
                .bearer_auth(token),
        )
        .await
    }

    pub async fn end_session(&self, token: &str, session: Uuid) -> Result<(), ClientError> {
        let path = format!("/api/v1/sessions/{session}");
        nothing(self.http.delete(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn access_tokens(&self, token: &str) -> Result<Vec<AccessToken>, ClientError> {
        answer(
            self.http
                .get(self.url("/api/v1/access-tokens"))
                .bearer_auth(token),
        )
        .await
    }

    pub async fn create_access_token(
        &self,
        token: &str,
        name: &str,
        expires_at: Option<Timestamp>,
    ) -> Result<CreatedAccessToken, ClientError> {
        let request = NewAccessToken {
            name: name.trim().to_owned(),
            expires_at,
        };
        answer(
            self.post(self.url("/api/v1/access-tokens"))
                .bearer_auth(token)
                .json(&request),
        )
        .await
    }

    pub async fn revoke_access_token(&self, token: &str, id: Uuid) -> Result<(), ClientError> {
        let path = format!("/api/v1/access-tokens/{id}");
        nothing(self.http.delete(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn change_password(
        &self,
        token: &str,
        current: &str,
        password: &str,
    ) -> Result<(), ClientError> {
        let request = PasswordChange {
            current_password: current.to_owned(),
            password: password.to_owned(),
        };
        nothing(
            self.post(self.url("/api/v1/me/password"))
                .bearer_auth(token)
                .json(&request),
        )
        .await
    }

    pub async fn start_two_factor(&self, token: &str) -> Result<TwoFactorSetup, ClientError> {
        answer(
            self.post(self.url("/api/v1/me/two-factor/setup"))
                .bearer_auth(token),
        )
        .await
    }

    pub async fn turn_on_two_factor(
        &self,
        token: &str,
        code: &str,
    ) -> Result<RecoveryCodes, ClientError> {
        let request = TwoFactorCode {
            code: code.trim().to_owned(),
        };
        answer(
            self.post(self.url("/api/v1/me/two-factor"))
                .bearer_auth(token)
                .json(&request),
        )
        .await
    }

    pub async fn turn_off_two_factor(&self, token: &str, code: &str) -> Result<(), ClientError> {
        let request = TwoFactorCode {
            code: code.trim().to_owned(),
        };
        nothing(
            self.post(self.url("/api/v1/me/two-factor/off"))
                .bearer_auth(token)
                .json(&request),
        )
        .await
    }

    pub async fn me(&self, token: &str) -> Result<Me, ClientError> {
        answer(self.http.get(self.url("/api/v1/me")).bearer_auth(token)).await
    }

    pub async fn change_me(&self, token: &str, change: &MeChange) -> Result<Me, ClientError> {
        answer(
            self.http
                .patch(self.url("/api/v1/me"))
                .bearer_auth(token)
                .json(change),
        )
        .await
    }

    pub async fn server_overview(&self, token: &str) -> Result<ServerOverview, ClientError> {
        answer(
            self.http
                .get(self.url("/api/v1/server/overview"))
                .bearer_auth(token),
        )
        .await
    }

    pub async fn server_organizations(
        &self,
        token: &str,
    ) -> Result<Vec<ServerOrganization>, ClientError> {
        answer(
            self.http
                .get(self.url("/api/v1/server/organizations"))
                .bearer_auth(token),
        )
        .await
    }

    pub async fn create_organization(
        &self,
        token: &str,
        request: &NewOrganization,
    ) -> Result<CreatedOrganization, ClientError> {
        answer(
            self.post(self.url("/api/v1/server/organizations"))
                .bearer_auth(token)
                .json(request),
        )
        .await
    }

    pub async fn server_users(&self, token: &str) -> Result<Vec<ServerUser>, ClientError> {
        answer(
            self.http
                .get(self.url("/api/v1/server/users"))
                .bearer_auth(token),
        )
        .await
    }

    pub async fn change_server_role(
        &self,
        token: &str,
        user: Uuid,
        server_admin: bool,
    ) -> Result<ServerUser, ClientError> {
        let path = format!("/api/v1/server/users/{user}");
        answer(
            self.http
                .patch(self.url(&path))
                .bearer_auth(token)
                .json(&ServerRoleChange { server_admin }),
        )
        .await
    }

    pub async fn create_reset_link(
        &self,
        token: &str,
        user: Uuid,
    ) -> Result<ResetLink, ClientError> {
        let path = format!("/api/v1/server/users/{user}/password-reset");
        answer(self.post(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn failed_jobs(&self, token: &str) -> Result<Vec<FailedJob>, ClientError> {
        answer(
            self.http
                .get(self.url("/api/v1/server/jobs"))
                .bearer_auth(token),
        )
        .await
    }

    pub async fn organizations(&self, token: &str) -> Result<Vec<Membership>, ClientError> {
        answer(
            self.http
                .get(self.url("/api/v1/organizations"))
                .bearer_auth(token),
        )
        .await
    }

    pub async fn projects(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<Project>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/projects");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    /// The archived and the deleted projects and packages, and the deleted pages of the wiki.
    pub async fn removed_items(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<RemovedItems, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/removed");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn set_project_state(
        &self,
        token: &str,
        project: Uuid,
        state: ItemState,
    ) -> Result<(), ClientError> {
        let address = self.url(&format!("/api/v1/projects/{project}/state"));
        let change = ItemStateChange {
            state,
            versions: Vec::new(),
        };
        nothing(self.http.put(address).bearer_auth(token).json(&change)).await
    }

    /// The pages of the wiki. The text of a page is the live document with the same ID.
    pub async fn wiki_pages(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<WikiPage>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/wiki");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    /// The pages whose text has all the words.
    pub async fn search_wiki(
        &self,
        token: &str,
        organization: Uuid,
        words: &str,
    ) -> Result<Vec<WikiMatch>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/wiki/search");
        let mut address = Url::parse(&self.url(&path)).map_err(|_| ClientError::Address)?;
        address.query_pairs_mut().append_pair("q", words);
        answer(self.http.get(address).bearer_auth(token)).await
    }

    pub async fn create_wiki_page(
        &self,
        token: &str,
        organization: Uuid,
        page: &NewWikiPage,
    ) -> Result<WikiPage, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/wiki");
        answer(self.post(self.url(&path)).bearer_auth(token).json(page)).await
    }

    pub async fn change_wiki_page(
        &self,
        token: &str,
        page: Uuid,
        change: &WikiPageChange,
    ) -> Result<WikiPage, ClientError> {
        let address = self.url(&format!("/api/v1/wiki-pages/{page}"));
        answer(self.http.patch(address).bearer_auth(token).json(change)).await
    }

    pub async fn set_wiki_page_state(
        &self,
        token: &str,
        page: Uuid,
        state: ItemState,
    ) -> Result<(), ClientError> {
        let address = self.url(&format!("/api/v1/wiki-pages/{page}/state"));
        let change = ItemStateChange {
            state,
            versions: Vec::new(),
        };
        nothing(self.http.put(address).bearer_auth(token).json(&change)).await
    }

    pub async fn set_package_state(
        &self,
        token: &str,
        organization: Uuid,
        name: &str,
        change: &ItemStateChange,
    ) -> Result<(), ClientError> {
        let path = format!("/api/v1/organizations/{organization}/packages/{name}/state");
        let request = self.http.put(self.url(&path)).bearer_auth(token);
        nothing(request.json(change)).await
    }

    pub async fn stages(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<ProjectStage>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/stages");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn set_stage(
        &self,
        token: &str,
        project: Uuid,
        change: &StageChange,
    ) -> Result<ProjectStage, ClientError> {
        let path = format!("/api/v1/projects/{project}/stage");
        answer(
            self.http
                .put(self.url(&path))
                .bearer_auth(token)
                .json(change),
        )
        .await
    }

    pub async fn annotations(
        &self,
        token: &str,
        edition: Uuid,
    ) -> Result<Vec<Annotation>, ClientError> {
        let path = format!("/api/v1/editions/{edition}/annotations");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn text_fixes(
        &self,
        token: &str,
        edition: Uuid,
    ) -> Result<Vec<TextFix>, ClientError> {
        let path = format!("/api/v1/editions/{edition}/text-fixes");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn fix_text(
        &self,
        token: &str,
        edition: Uuid,
        fix: &NewTextFix,
    ) -> Result<(), ClientError> {
        let path = format!("/api/v1/editions/{edition}/text-fixes");
        nothing(self.post(self.url(&path)).bearer_auth(token).json(fix)).await
    }

    pub async fn add_annotation(
        &self,
        token: &str,
        edition: Uuid,
        annotation: &NewAnnotation,
    ) -> Result<Annotation, ClientError> {
        let path = format!("/api/v1/editions/{edition}/annotations");
        answer(
            self.post(self.url(&path))
                .bearer_auth(token)
                .json(annotation),
        )
        .await
    }

    pub async fn change_annotation(
        &self,
        token: &str,
        annotation: Uuid,
        change: &AnnotationChange,
    ) -> Result<Annotation, ClientError> {
        let path = format!("/api/v1/annotations/{annotation}");
        answer(
            self.http
                .patch(self.url(&path))
                .bearer_auth(token)
                .json(change),
        )
        .await
    }

    pub async fn delete_annotation(
        &self,
        token: &str,
        annotation: Uuid,
    ) -> Result<(), ClientError> {
        let address = self.url(&format!("/api/v1/annotations/{annotation}"));
        nothing(self.http.delete(address).bearer_auth(token)).await
    }

    pub async fn reply_to_annotation(
        &self,
        token: &str,
        annotation: Uuid,
        text: String,
    ) -> Result<Annotation, ClientError> {
        let path = format!("/api/v1/annotations/{annotation}/replies");
        answer(
            self.post(self.url(&path))
                .bearer_auth(token)
                .json(&NewComment { text }),
        )
        .await
    }

    pub async fn delete_annotation_reply(
        &self,
        token: &str,
        annotation: Uuid,
        reply: Uuid,
    ) -> Result<Annotation, ClientError> {
        let path = format!("/api/v1/annotations/{annotation}/replies/{reply}");
        answer(self.http.delete(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn check_quotations(
        &self,
        token: &str,
        organization: Uuid,
        quotations: &[Quotation],
    ) -> Result<Vec<QuotationCheck>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/library/quotations");
        answer(
            self.post(self.url(&path))
                .bearer_auth(token)
                .json(quotations),
        )
        .await
    }

    pub async fn packages(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<TeamPackage>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/packages");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    /// The draft of the next version of a package. An administrator makes it with the first call.
    pub async fn open_draft(&self, token: &str, package: Uuid) -> Result<Project, ClientError> {
        let address = self.url(&format!("/api/v1/packages/{package}/draft"));
        answer(self.http.post(address).bearer_auth(token)).await
    }

    /// Publishes an archive. If it comes from a draft, the server notes its version there.
    pub async fn publish_package(
        &self,
        token: &str,
        organization: Uuid,
        archive: Vec<u8>,
        draft: Option<Uuid>,
    ) -> Result<TeamPackage, ClientError> {
        let from = draft.map_or_else(String::new, |draft| format!("?draft={draft}"));
        let path = format!("/api/v1/organizations/{organization}/packages{from}");
        let request = self
            .uploads
            .post(self.url(&path))
            .bearer_auth(token)
            .header(CONTENT_TYPE, "application/gzip");
        upload(request, archive, answer).await
    }

    pub async fn package_archive(
        &self,
        token: &str,
        package: Uuid,
    ) -> Result<Vec<u8>, ClientError> {
        self.download(token, &format!("/api/v1/packages/{package}"))
            .await
    }

    pub async fn delete_package(&self, token: &str, package: Uuid) -> Result<(), ClientError> {
        let address = self.url(&format!("/api/v1/packages/{package}"));
        nothing(self.http.delete(address).bearer_auth(token)).await
    }

    pub async fn house_style(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<HouseStyleText, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/house-style");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    /// The numbers that a book has, or the free ones. `skip` is the count that the caller has.
    pub async fn isbns(
        &self,
        token: &str,
        organization: Uuid,
        (is_taken, words): (bool, &str),
        skip: usize,
    ) -> Result<IsbnList, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/isbns");
        let mut address = Url::parse(&self.url(&path)).map_err(|_| ClientError::Address)?;
        address
            .query_pairs_mut()
            .append_pair("taken", if is_taken { "true" } else { "false" })
            .append_pair("words", words)
            .append_pair("skip", &skip.to_string());
        answer(self.http.get(address).bearer_auth(token)).await
    }

    pub async fn add_isbns(
        &self,
        token: &str,
        organization: Uuid,
        text: &str,
    ) -> Result<AddedIsbns, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/isbns");
        let new = NewIsbns {
            text: text.to_owned(),
        };
        let request = self.http.post(self.url(&path)).json(&new);
        answer(request.bearer_auth(token)).await
    }

    pub async fn remove_isbn(
        &self,
        token: &str,
        organization: Uuid,
        digits: &str,
    ) -> Result<(), ClientError> {
        let path = format!("/api/v1/organizations/{organization}/isbns/{digits}");
        nothing(self.http.delete(self.url(&path)).bearer_auth(token)).await
    }

    /// Gives the number to a book outside Presswork.
    pub async fn mark_isbn(
        &self,
        token: &str,
        organization: Uuid,
        digits: &str,
        mark: &IsbnMark,
    ) -> Result<ListedIsbn, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/isbns/{digits}");
        let request = self.http.put(self.url(&path)).json(mark);
        answer(request.bearer_auth(token)).await
    }

    pub async fn free_isbn(
        &self,
        token: &str,
        organization: Uuid,
        digits: &str,
    ) -> Result<(), ClientError> {
        let path = format!("/api/v1/organizations/{organization}/isbns/{digits}/free");
        nothing(self.http.post(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn project_isbns(
        &self,
        token: &str,
        project: Uuid,
    ) -> Result<ProjectIsbns, ClientError> {
        let path = format!("/api/v1/projects/{project}/isbns");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn take_isbn(
        &self,
        token: &str,
        project: Uuid,
        request: &TakeIsbn,
    ) -> Result<ListedIsbn, ClientError> {
        let path = format!("/api/v1/projects/{project}/isbns");
        let request = self.http.post(self.url(&path)).json(request);
        answer(request.bearer_auth(token)).await
    }

    pub async fn set_house_style(
        &self,
        token: &str,
        organization: Uuid,
        text: &str,
    ) -> Result<HouseStyleText, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/house-style");
        let change = HouseStyleChange {
            text: text.to_owned(),
        };
        answer(
            self.http
                .put(self.url(&path))
                .bearer_auth(token)
                .json(&change),
        )
        .await
    }

    pub async fn create_project(
        &self,
        token: &str,
        organization: Uuid,
        name: &str,
    ) -> Result<Project, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/projects");
        let request = NewProject {
            name: name.to_owned(),
        };
        answer(self.post(self.url(&path)).bearer_auth(token).json(&request)).await
    }

    pub async fn documents(
        &self,
        token: &str,
        project: Uuid,
    ) -> Result<Vec<Document>, ClientError> {
        let path = format!("/api/v1/projects/{project}/documents");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn create_document(
        &self,
        token: &str,
        project: Uuid,
        path: &str,
    ) -> Result<Document, ClientError> {
        let address = self.url(&format!("/api/v1/projects/{project}/documents"));
        let request = NewDocument {
            path: path.to_owned(),
        };
        answer(self.post(address).bearer_auth(token).json(&request)).await
    }

    pub async fn rename_document(
        &self,
        token: &str,
        document: Uuid,
        path: &str,
    ) -> Result<Document, ClientError> {
        let address = self.url(&format!("/api/v1/documents/{document}"));
        let request = PathChange {
            path: path.to_owned(),
        };
        answer(self.http.patch(address).bearer_auth(token).json(&request)).await
    }

    pub async fn rename_project(
        &self,
        token: &str,
        project: Uuid,
        name: &str,
    ) -> Result<Project, ClientError> {
        let address = self.url(&format!("/api/v1/projects/{project}"));
        let request = ProjectChange {
            name: name.to_owned(),
        };
        answer(self.http.patch(address).bearer_auth(token).json(&request)).await
    }

    pub async fn delete_document(&self, token: &str, document: Uuid) -> Result<(), ClientError> {
        let address = self.url(&format!("/api/v1/documents/{document}"));
        nothing(self.http.delete(address).bearer_auth(token)).await
    }

    pub async fn project_files(
        &self,
        token: &str,
        project: Uuid,
    ) -> Result<Vec<ProjectFile>, ClientError> {
        let path = format!("/api/v1/projects/{project}/files");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn put_project_file(
        &self,
        token: &str,
        project: Uuid,
        path: &str,
        content: Vec<u8>,
    ) -> Result<ProjectFile, ClientError> {
        let address = self.url(&format!("/api/v1/projects/{project}/files"));
        let mut address = Url::parse(&address).map_err(|_| ClientError::Address)?;
        address.query_pairs_mut().append_pair("path", path);
        let request = self.uploads.put(address).bearer_auth(token);
        upload(request, content, answer).await
    }

    pub async fn project_file(&self, token: &str, file: Uuid) -> Result<Vec<u8>, ClientError> {
        self.download(token, &format!("/api/v1/project-files/{file}"))
            .await
    }

    pub async fn rename_project_file(
        &self,
        token: &str,
        file: Uuid,
        path: &str,
    ) -> Result<ProjectFile, ClientError> {
        let address = self.url(&format!("/api/v1/project-files/{file}"));
        let request = PathChange {
            path: path.to_owned(),
        };
        answer(self.http.patch(address).bearer_auth(token).json(&request)).await
    }

    pub async fn delete_project_file(&self, token: &str, file: Uuid) -> Result<(), ClientError> {
        let address = self.url(&format!("/api/v1/project-files/{file}"));
        nothing(self.http.delete(address).bearer_auth(token)).await
    }

    pub async fn tasks(&self, token: &str, project: Uuid) -> Result<Vec<Task>, ClientError> {
        let path = format!("/api/v1/projects/{project}/tasks");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    /// How each book of the user stands on this day.
    pub async fn book_status(
        &self,
        token: &str,
        today: Date,
    ) -> Result<Vec<BookStatus>, ClientError> {
        let address = self.url(&format!("/api/v1/book-status?today={today}"));
        answer(self.http.get(address).bearer_auth(token)).await
    }

    pub async fn assigned_tasks(&self, token: &str) -> Result<Vec<AssignedTask>, ClientError> {
        answer(self.http.get(self.url("/api/v1/tasks")).bearer_auth(token)).await
    }

    pub async fn task_comments(
        &self,
        token: &str,
        task: Uuid,
    ) -> Result<Vec<Comment>, ClientError> {
        let path = format!("/api/v1/tasks/{task}/comments");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn comment_task(
        &self,
        token: &str,
        task: Uuid,
        text: &str,
    ) -> Result<Comment, ClientError> {
        let path = format!("/api/v1/tasks/{task}/comments");
        let request = NewComment {
            text: text.to_owned(),
        };
        answer(self.post(self.url(&path)).bearer_auth(token).json(&request)).await
    }

    pub async fn create_task(
        &self,
        token: &str,
        project: Uuid,
        new: &NewTask,
    ) -> Result<Task, ClientError> {
        let path = format!("/api/v1/projects/{project}/tasks");
        answer(self.post(self.url(&path)).bearer_auth(token).json(new)).await
    }

    /// Makes all the tasks, or none of them.
    pub async fn create_tasks(
        &self,
        token: &str,
        project: Uuid,
        tasks: Vec<NewTask>,
    ) -> Result<Vec<Task>, ClientError> {
        let path = format!("/api/v1/projects/{project}/tasks/batch");
        let new = NewTasks { tasks };
        answer(self.post(self.url(&path)).bearer_auth(token).json(&new)).await
    }

    pub async fn add_checklist_item(
        &self,
        token: &str,
        task: Uuid,
        text: &str,
    ) -> Result<Task, ClientError> {
        let path = format!("/api/v1/tasks/{task}/checklist");
        let new = NewChecklistItem {
            text: text.to_owned(),
        };
        answer(self.post(self.url(&path)).bearer_auth(token).json(&new)).await
    }

    pub async fn change_checklist_item(
        &self,
        token: &str,
        task: Uuid,
        item: Uuid,
        change: &ChecklistItemChange,
    ) -> Result<Task, ClientError> {
        let path = format!("/api/v1/tasks/{task}/checklist/{item}");
        answer(
            self.http
                .patch(self.url(&path))
                .bearer_auth(token)
                .json(change),
        )
        .await
    }

    pub async fn delete_checklist_item(
        &self,
        token: &str,
        task: Uuid,
        item: Uuid,
    ) -> Result<Task, ClientError> {
        let path = format!("/api/v1/tasks/{task}/checklist/{item}");
        answer(self.http.delete(self.url(&path)).bearer_auth(token)).await
    }

    /// What the person can do in the project, for each function that needs a permission.
    pub async fn permissions(
        &self,
        token: &str,
        project: Uuid,
    ) -> Result<Vec<PermissionState>, ClientError> {
        let path = format!("/api/v1/projects/{project}/permissions");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn request_permission(
        &self,
        token: &str,
        project: Uuid,
        new: &NewPermissionRequest,
    ) -> Result<PermissionState, ClientError> {
        let path = format!("/api/v1/projects/{project}/permission-requests");
        answer(self.post(self.url(&path)).bearer_auth(token).json(new)).await
    }

    pub async fn answer_permission_request(
        &self,
        token: &str,
        request: Uuid,
        answer: PermissionAnswer,
    ) -> Result<(), ClientError> {
        let path = format!("/api/v1/permission-requests/{request}/answer");
        nothing(
            self.post(self.url(&path))
                .bearer_auth(token)
                .json(&PermissionDecision { answer }),
        )
        .await
    }

    /// Whether the person can use Claude, with a permission in the open project.
    pub async fn claude(
        &self,
        token: &str,
        organization: Uuid,
        project: Option<Uuid>,
    ) -> Result<ClaudeState, ClientError> {
        let mut path = format!("/api/v1/organizations/{organization}/claude");
        if let Some(project) = project {
            path = format!("{path}?project={project}");
        }
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn set_claude_limit(
        &self,
        token: &str,
        organization: Uuid,
        monthly_limit: u32,
    ) -> Result<ClaudeAccount, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/claude/limit");
        let request = self.http.put(self.url(&path)).bearer_auth(token);
        answer(request.json(&ClaudeLimit { monthly_limit })).await
    }

    pub async fn permit_claude(
        &self,
        token: &str,
        organization: Uuid,
        person: Uuid,
        permitted: bool,
    ) -> Result<ClaudeAccount, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/claude/people/{person}");
        let request = self.http.put(self.url(&path)).bearer_auth(token);
        answer(request.json(&ClaudePermit { permitted })).await
    }

    /// Starts to read a table. The answer has its ID for [`Self::lifted_table`].
    pub async fn lift_table(
        &self,
        token: &str,
        organization: Uuid,
        picture: &TablePicture,
    ) -> Result<LiftedTable, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/claude/tables");
        let request = self.post(self.url(&path)).bearer_auth(token);
        answer(request.json(picture)).await
    }

    pub async fn lifted_table(&self, token: &str, table: Uuid) -> Result<LiftedTable, ClientError> {
        let path = format!("/api/v1/claude/tables/{table}");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn task_templates(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<TaskTemplate>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/task-templates");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn create_task_template(
        &self,
        token: &str,
        organization: Uuid,
        new: &NewTaskTemplate,
    ) -> Result<TaskTemplate, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/task-templates");
        answer(self.post(self.url(&path)).bearer_auth(token).json(new)).await
    }

    pub async fn replace_task_template(
        &self,
        token: &str,
        template: Uuid,
        new: &NewTaskTemplate,
    ) -> Result<TaskTemplate, ClientError> {
        let path = format!("/api/v1/task-templates/{template}");
        answer(self.http.put(self.url(&path)).bearer_auth(token).json(new)).await
    }

    pub async fn delete_task_template(
        &self,
        token: &str,
        template: Uuid,
    ) -> Result<(), ClientError> {
        let path = format!("/api/v1/task-templates/{template}");
        match nothing(self.http.delete(self.url(&path)).bearer_auth(token)).await {
            Err(ClientError::Refused { code, .. }) if code == "not_found" => Ok(()),
            answer => answer,
        }
    }

    pub async fn update_task(
        &self,
        token: &str,
        task: Uuid,
        change: &TaskChange,
    ) -> Result<Task, ClientError> {
        let path = format!("/api/v1/tasks/{task}");
        answer(
            self.http
                .patch(self.url(&path))
                .bearer_auth(token)
                .json(change),
        )
        .await
    }

    pub async fn delete_task(&self, token: &str, task: Uuid) -> Result<(), ClientError> {
        let path = format!("/api/v1/tasks/{task}");
        match nothing(self.http.delete(self.url(&path)).bearer_auth(token)).await {
            Err(ClientError::Refused { code, .. }) if code == "not_found" => Ok(()),
            answer => answer,
        }
    }

    pub async fn revisions(
        &self,
        token: &str,
        project: Uuid,
    ) -> Result<Vec<Revision>, ClientError> {
        let path = format!("/api/v1/projects/{project}/revisions");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn create_revision(
        &self,
        token: &str,
        project: Uuid,
        message: &str,
    ) -> Result<Revision, ClientError> {
        let path = format!("/api/v1/projects/{project}/revisions");
        let request = NewRevision {
            message: message.to_owned(),
        };
        answer(self.post(self.url(&path)).bearer_auth(token).json(&request)).await
    }

    pub async fn revision_text(
        &self,
        token: &str,
        revision: Uuid,
        document: Uuid,
    ) -> Result<RevisionText, ClientError> {
        let path = format!("/api/v1/revisions/{revision}/documents/{document}");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn edits(&self, token: &str, document: Uuid) -> Result<Vec<EditStep>, ClientError> {
        let path = format!("/api/v1/documents/{document}/edits");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn edit_text(
        &self,
        token: &str,
        document: Uuid,
        sequence: i64,
    ) -> Result<EditText, ClientError> {
        let path = format!("/api/v1/documents/{document}/edits/{sequence}");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn tickets(&self, token: &str, document: Uuid) -> Result<Vec<Ticket>, ClientError> {
        let path = format!("/api/v1/documents/{document}/tickets");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn project_tickets(
        &self,
        token: &str,
        project: Uuid,
    ) -> Result<Vec<Ticket>, ClientError> {
        let path = format!("/api/v1/projects/{project}/tickets");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn assigned_tickets(&self, token: &str) -> Result<Vec<AssignedTicket>, ClientError> {
        answer(
            self.http
                .get(self.url("/api/v1/tickets"))
                .bearer_auth(token),
        )
        .await
    }

    pub async fn create_ticket(
        &self,
        token: &str,
        document: Uuid,
        new: &NewTicket,
    ) -> Result<Ticket, ClientError> {
        let path = format!("/api/v1/documents/{document}/tickets");
        answer(self.post(self.url(&path)).bearer_auth(token).json(new)).await
    }

    pub async fn comment_ticket(
        &self,
        token: &str,
        ticket: Uuid,
        text: &str,
    ) -> Result<Ticket, ClientError> {
        let path = format!("/api/v1/tickets/{ticket}/comments");
        let request = NewComment {
            text: text.to_owned(),
        };
        answer(self.post(self.url(&path)).bearer_auth(token).json(&request)).await
    }

    pub async fn change_ticket(
        &self,
        token: &str,
        ticket: Uuid,
        change: &TicketChange,
    ) -> Result<Ticket, ClientError> {
        let path = format!("/api/v1/tickets/{ticket}");
        answer(
            self.http
                .patch(self.url(&path))
                .bearer_auth(token)
                .json(change),
        )
        .await
    }

    pub async fn members(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<Member>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/members");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn memberships(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<OrganizationMember>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/memberships");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn overview(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<OrganizationOverview, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/overview");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn audit(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<AuditEvent>, ClientError> {
        let path = format!(
            "/api/v1/organizations/{organization}/audit?permissions=true&items=true&roles=true&wiki=true&isbns=true"
        );
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn change_role(
        &self,
        token: &str,
        organization: Uuid,
        user: Uuid,
        change: RoleChange,
    ) -> Result<OrganizationMember, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/memberships/{user}");
        answer(
            self.http
                .patch(self.url(&path))
                .bearer_auth(token)
                .json(&change),
        )
        .await
    }

    pub async fn roles(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<OrganizationRole>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/roles");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn create_role(
        &self,
        token: &str,
        organization: Uuid,
        role: &NewRole,
    ) -> Result<OrganizationRole, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/roles");
        answer(self.post(self.url(&path)).bearer_auth(token).json(role)).await
    }

    pub async fn edit_role(
        &self,
        token: &str,
        role: Uuid,
        edit: &RoleEdit,
    ) -> Result<OrganizationRole, ClientError> {
        let path = format!("/api/v1/roles/{role}");
        let request = self.http.patch(self.url(&path));
        answer(request.bearer_auth(token).json(edit)).await
    }

    pub async fn delete_role(&self, token: &str, role: Uuid) -> Result<(), ClientError> {
        let path = format!("/api/v1/roles/{role}");
        nothing(self.http.delete(self.url(&path)).bearer_auth(token)).await
    }

    /// The members who see the project.
    pub async fn project_members(
        &self,
        token: &str,
        project: Uuid,
    ) -> Result<Vec<Member>, ClientError> {
        let path = format!("/api/v1/projects/{project}/members");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    /// The projects that an administrator assigned to a member.
    pub async fn assigned_projects(
        &self,
        token: &str,
        organization: Uuid,
        user: Uuid,
    ) -> Result<Vec<Uuid>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/memberships/{user}/projects");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn assign_project(
        &self,
        token: &str,
        project: Uuid,
        user: Uuid,
        assigned: bool,
    ) -> Result<(), ClientError> {
        let url = self.url(&format!("/api/v1/projects/{project}/members/{user}"));
        let request = if assigned {
            self.http.put(url)
        } else {
            self.http.delete(url)
        };
        nothing(request.bearer_auth(token)).await
    }

    pub async fn remove_member(
        &self,
        token: &str,
        organization: Uuid,
        user: Uuid,
    ) -> Result<(), ClientError> {
        let path = format!("/api/v1/organizations/{organization}/memberships/{user}");
        nothing(self.http.delete(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn invites(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<PendingInvite>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/invites");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn create_invite(
        &self,
        token: &str,
        organization: Uuid,
        invite: &NewInvite,
    ) -> Result<CreatedInvite, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/invites");
        answer(self.post(self.url(&path)).bearer_auth(token).json(invite)).await
    }

    pub async fn revoke_invite(
        &self,
        token: &str,
        organization: Uuid,
        invite: Uuid,
    ) -> Result<(), ClientError> {
        let path = format!("/api/v1/organizations/{organization}/invites/{invite}");
        nothing(self.http.delete(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn channels(
        &self,
        token: &str,
        organization: Uuid,
    ) -> Result<Vec<Channel>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/channels");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn create_channel(
        &self,
        token: &str,
        organization: Uuid,
        name: &str,
        private: bool,
    ) -> Result<Channel, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/channels");
        let request = NewChannel {
            name: name.to_owned(),
            private,
        };
        answer(self.post(self.url(&path)).bearer_auth(token).json(&request)).await
    }

    pub async fn add_channel_members(
        &self,
        token: &str,
        channel: Uuid,
        members: &[Uuid],
    ) -> Result<Channel, ClientError> {
        let path = format!("/api/v1/channels/{channel}/members");
        let request = NewChannelMembers {
            members: members.to_vec(),
        };
        answer(self.post(self.url(&path)).bearer_auth(token).json(&request)).await
    }

    pub async fn post_chat_message(
        &self,
        token: &str,
        channel: Uuid,
        text: &str,
        reply_to: Option<Uuid>,
    ) -> Result<presswork_api::live::ChatMessage, ClientError> {
        let path = format!("/api/v1/channels/{channel}/messages");
        let request = NewChatMessage {
            text: text.to_owned(),
            reply_to,
        };
        answer(self.post(self.url(&path)).bearer_auth(token).json(&request)).await
    }

    pub async fn remove_channel_member(
        &self,
        token: &str,
        channel: Uuid,
        member: Uuid,
    ) -> Result<(), ClientError> {
        let path = format!("/api/v1/channels/{channel}/members/{member}");
        nothing(self.http.delete(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn direct_channel(
        &self,
        token: &str,
        organization: Uuid,
        members: &[Uuid],
    ) -> Result<Channel, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/direct-channels");
        let request = NewDirectChannel {
            members: members.to_vec(),
        };
        answer(self.post(self.url(&path)).bearer_auth(token).json(&request)).await
    }

    pub async fn reference(
        &self,
        token: &str,
        organization: Uuid,
        number: i64,
    ) -> Result<Reference, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/numbers/{number}?pages=true");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn share_chat_file(
        &self,
        token: &str,
        channel: Uuid,
        name: &str,
        media_type: &str,
        content: Vec<u8>,
        reply_to: Option<Uuid>,
    ) -> Result<presswork_api::live::ChatMessage, ClientError> {
        let path = format!("/api/v1/channels/{channel}/files");
        let mut address = Url::parse(&self.url(&path)).map_err(|_| ClientError::Address)?;
        {
            let mut query = address.query_pairs_mut();
            query.append_pair("name", name);
            if let Some(reply_to) = reply_to {
                query.append_pair("reply_to", &reply_to.to_string());
            }
        }
        let request = self
            .uploads
            .post(address)
            .bearer_auth(token)
            .header(CONTENT_TYPE, media_type);
        upload(request, content, answer).await
    }

    pub async fn library_file(&self, token: &str, edition: Uuid) -> Result<Vec<u8>, ClientError> {
        self.download(token, &format!("/api/v1/editions/{edition}/file"))
            .await
    }

    pub async fn chat_file(&self, token: &str, file: Uuid) -> Result<Vec<u8>, ClientError> {
        self.download(token, &format!("/api/v1/chat-files/{file}"))
            .await
    }

    async fn download(&self, token: &str, path: &str) -> Result<Vec<u8>, ClientError> {
        let response = self
            .http
            .get(self.url(path))
            .bearer_auth(token)
            .send()
            .await?;
        if response.status().is_success() {
            return Ok(response.bytes().await?.to_vec());
        }
        Err(refusal(response).await)
    }

    pub async fn proofs(&self, token: &str, project: Uuid) -> Result<Vec<Proof>, ClientError> {
        let path = format!("/api/v1/projects/{project}/proofs");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn create_proof(
        &self,
        token: &str,
        project: Uuid,
        proof: &NewProof,
    ) -> Result<CreatedProof, ClientError> {
        let path = format!("/api/v1/projects/{project}/proofs");
        answer(self.post(self.url(&path)).bearer_auth(token).json(proof)).await
    }

    pub async fn put_proof_page(
        &self,
        token: &str,
        proof: Uuid,
        page: usize,
        image: Vec<u8>,
    ) -> Result<(), ClientError> {
        let path = format!("/api/v1/proofs/{proof}/pages/{page}");
        let request = self
            .uploads
            .put(self.url(&path))
            .bearer_auth(token)
            .header(CONTENT_TYPE, PNG);
        upload(request, image, nothing).await
    }

    pub async fn close_proof(&self, token: &str, proof: Uuid) -> Result<(), ClientError> {
        let path = format!("/api/v1/proofs/{proof}");
        nothing(self.http.delete(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn proof_comments(
        &self,
        token: &str,
        proof: Uuid,
    ) -> Result<Vec<ProofComment>, ClientError> {
        let path = format!("/api/v1/proofs/{proof}/comments");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    #[must_use]
    pub fn proof_link(&self, token: &str) -> String {
        self.url(&format!("/proofs/{token}"))
    }

    pub async fn notifications(&self, token: &str) -> Result<Vec<Notification>, ClientError> {
        answer(
            self.http
                .get(
                    self.url("/api/v1/notifications?chat=true&tasks=true&proofs=true&library=true&permissions=true"),
                )
                .bearer_auth(token),
        )
        .await
    }

    pub async fn read_notifications(&self, token: &str, ids: &[Uuid]) -> Result<(), ClientError> {
        let request = ReadNotifications { ids: ids.to_vec() };
        nothing(
            self.post(self.url("/api/v1/notifications/read"))
                .bearer_auth(token)
                .json(&request),
        )
        .await
    }

    pub async fn works(&self, token: &str, organization: Uuid) -> Result<Vec<Work>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/works");
        answer(self.http.get(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn create_work(
        &self,
        token: &str,
        organization: Uuid,
        new: &NewWork,
    ) -> Result<Work, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/works");
        answer(self.post(self.url(&path)).bearer_auth(token).json(new)).await
    }

    pub async fn add_edition(
        &self,
        token: &str,
        work: Uuid,
        new: &NewEdition,
    ) -> Result<Edition, ClientError> {
        let path = format!("/api/v1/works/{work}/editions");
        answer(self.post(self.url(&path)).bearer_auth(token).json(new)).await
    }

    pub async fn set_standard(&self, token: &str, edition: Uuid) -> Result<Work, ClientError> {
        let path = format!("/api/v1/editions/{edition}/standard");
        answer(self.post(self.url(&path)).bearer_auth(token)).await
    }

    pub async fn set_page_map(
        &self,
        token: &str,
        edition: Uuid,
        corrections: Vec<PageRange>,
    ) -> Result<Work, ClientError> {
        let path = format!("/api/v1/editions/{edition}/page-map");
        let request = PageMap { corrections };
        answer(
            self.http
                .put(self.url(&path))
                .bearer_auth(token)
                .json(&request),
        )
        .await
    }

    pub async fn upload_file(
        &self,
        token: &str,
        edition: Uuid,
        file: Vec<u8>,
    ) -> Result<Work, ClientError> {
        let path = format!("/api/v1/editions/{edition}/file");
        let request = self
            .uploads
            .put(self.url(&path))
            .bearer_auth(token)
            .header(CONTENT_TYPE, PDF);
        upload(request, file, answer).await
    }

    pub async fn search(
        &self,
        token: &str,
        organization: Uuid,
        words: &str,
    ) -> Result<Vec<SearchHit>, ClientError> {
        let path = format!("/api/v1/organizations/{organization}/library/search");
        let mut address = Url::parse(&self.url(&path)).map_err(|_| ClientError::Address)?;
        address.query_pairs_mut().append_pair("q", words);
        answer(self.http.get(address).bearer_auth(token)).await
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.server)
    }

    fn post(&self, address: impl IntoUrl) -> RequestBuilder {
        let request = self.http.post(address);
        match self.key {
            Some(key) => request.header(IDEMPOTENCY_KEY, key.to_string()),
            None => request,
        }
    }
}

fn link_token<'a>(token: &'a str, prefix: &str) -> Result<&'a str, ClientError> {
    let token = token.trim();
    let valid = token.len() > prefix.len()
        && token.starts_with(prefix)
        && token
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');
    if valid {
        Ok(token)
    } else {
        Err(ClientError::Token)
    }
}

async fn answer<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, ClientError> {
    let response = request.send().await?;
    if response.status().is_success() {
        return Ok(response.json().await?);
    }
    Err(refusal(response).await)
}

async fn nothing(request: RequestBuilder) -> Result<(), ClientError> {
    let response = request.send().await?;
    if response.status().is_success() {
        return Ok(());
    }
    Err(refusal(response).await)
}

async fn refusal(response: reqwest::Response) -> ClientError {
    let status = response.status();
    match response.json::<ApiError>().await {
        Ok(error) => ClientError::Refused {
            code: error.code,
            message: error.message,
        },
        Err(_) => ClientError::Status(status.as_u16()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axum::body::Bytes;
    use axum::extract::{Path, Query};
    use axum::http::{HeaderMap, StatusCode, Uri};
    use axum::routing::{get, patch, post, put};
    use axum::{Json, Router};
    use jiff::Timestamp;
    use presswork_api::{
        Anchor, ApiError, Comment, Document, EditStep, EditText, Edition, FileState, LabelStyle,
        LibraryFile, Membership, NewComment, NewDocument, NewEdition, NewRevision, NewTask,
        NewTicket, NewWork, PageMap, PageRange, Project, Revision, RevisionText, Role, SearchHit,
        Session, SignIn, SignedIn, Task, TaskChange, TaskState, Ticket, TicketChange, TicketState,
        Work,
    };
    use presswork_api::{IsbnForm, NotificationKind, Patch, SummaryEmail};
    use tokio::net::TcpListener;
    use uuid::Uuid;

    use presswork_api::Stage;

    use super::*;

    const PRESS: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0001);
    const NOTES: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0002);
    const MAIN: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0003);

    async fn serve(router: Router) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        format!("http://{address}/")
    }

    fn signed_in(headers: &HeaderMap) -> bool {
        headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            == Some("Bearer pws_ann")
    }

    fn refused() -> (StatusCode, Json<ApiError>) {
        (
            StatusCode::UNAUTHORIZED,
            Json(ApiError {
                code: "unauthenticated".to_owned(),
                message: "Sign in to use this function.".to_owned(),
            }),
        )
    }

    #[test]
    fn a_link_token_needs_its_prefix_and_only_letters_digits_and_underscores() {
        assert_eq!(link_token(" pwi_ab12 ", INVITE_PREFIX).unwrap(), "pwi_ab12");
        for token in ["pwr_ab12", "pwi_", "pwi_ab/../x", "pwi_a b", ""] {
            assert!(
                matches!(link_token(token, INVITE_PREFIX), Err(ClientError::Token)),
                "{token}"
            );
        }
    }

    fn links_press() -> Router {
        Router::new()
            .route(
                "/api/v1/invites/{token}/accept",
                post(
                    |Path(token): Path<String>, Json(request): Json<AcceptInvite>| async move {
                        if token != "pwi_good" {
                            return Err(refused());
                        }
                        Ok((
                            StatusCode::CREATED,
                            Json(Joined {
                                organization_id: PRESS,
                                role: Role::Member,
                                token: "pws_bob".to_owned(),
                                session: Session {
                                    id: Uuid::nil(),
                                    device: request.device,
                                    created_at: Timestamp::UNIX_EPOCH,
                                    last_used_at: Timestamp::UNIX_EPOCH,
                                    current: true,
                                },
                                user_name: request.name,
                            }),
                        ))
                    },
                ),
            )
            .route(
                "/api/v1/password-resets/{token}",
                post(
                    |Path(token): Path<String>, Json(request): Json<NewPassword>| async move {
                        if token != "pwr_good" || request.password.len() < 12 {
                            return Err(refused());
                        }
                        Ok(StatusCode::NO_CONTENT)
                    },
                ),
            )
            .route(
                "/api/v1/password-resets",
                post(|Json(request): Json<ResetRequest>| async move {
                    if request.email != "ann@example.com" {
                        return Err(refused());
                    }
                    Ok(StatusCode::ACCEPTED)
                }),
            )
    }

    #[tokio::test]
    async fn a_reset_request_sends_the_email_address() {
        let api = Api::new(&serve(links_press()).await).unwrap();

        api.request_password_reset(" ann@example.com ")
            .await
            .unwrap();

        assert!(api.request_password_reset("bob@example.com").await.is_err());
    }

    #[tokio::test]
    async fn an_invite_gives_a_session_and_a_reset_sets_a_password() {
        let api = Api::new(&serve(links_press()).await).unwrap();

        let joined = api
            .accept_invite("pwi_good", "Bob", "correct horse battery", "Laptop", None)
            .await
            .unwrap();
        api.reset_password("pwr_good", "a brand new password")
            .await
            .unwrap();

        assert_eq!(joined.token, "pws_bob");
        assert_eq!(joined.user_name, "Bob");
        assert_eq!(joined.session.device, "Laptop");
        assert!(
            api.accept_invite("pwi_used", "Bob", "correct horse battery", "Laptop", None)
                .await
                .is_err()
        );
        assert!(matches!(
            api.reset_password("pwi_good", "a brand new password").await,
            Err(ClientError::Token)
        ));
    }

    fn server_press() -> Router {
        Router::new()
            .route(
                "/api/v1/me",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(Me {
                        id: Uuid::from_u128(1),
                        name: "Ann".to_owned(),
                        email: "ann@example.com".to_owned(),
                        server_admin: true,
                        summary_email: None,
                        two_factor: false,
                    }))
                }),
            )
            .route(
                "/api/v1/server/overview",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(ServerOverview {
                        version: "0.3.0".to_owned(),
                        database_version: 21,
                        started_at: Timestamp::UNIX_EPOCH,
                        organizations: 2,
                        users: 3,
                        server_admins: 1,
                        active_sessions: 3,
                        library_files: 0,
                        library_bytes: 0,
                        jobs: presswork_api::JobCounts::default(),
                        backups: None,
                    }))
                }),
            )
            .route(
                "/api/v1/server/organizations",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(Vec::<ServerOrganization>::new()))
                })
                .post(
                    |headers: HeaderMap, Json(request): Json<NewOrganization>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok((
                            StatusCode::CREATED,
                            Json(CreatedOrganization {
                                id: PRESS,
                                name: request.name,
                                invite: CreatedInvite {
                                    token: "pwi_first".to_owned(),
                                    email: request.administrator,
                                    role: Role::Administrator,
                                    expires_at: Timestamp::UNIX_EPOCH,
                                    emailed: false,
                                },
                            }),
                        ))
                    },
                ),
            )
            .merge(server_people_press())
    }

    fn server_user() -> ServerUser {
        ServerUser {
            id: Uuid::from_u128(2),
            name: "Bob".to_owned(),
            email: "bob@example.com".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
            organizations: 1,
            server_admin: false,
            last_seen: None,
        }
    }

    fn server_people_press() -> Router {
        let user = server_user;
        Router::new()
            .route(
                "/api/v1/server/users",
                get(move |headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![user()]))
                }),
            )
            .route(
                "/api/v1/server/users/{id}",
                axum::routing::patch(
                    move |headers: HeaderMap, Json(change): Json<ServerRoleChange>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok(Json(ServerUser {
                            server_admin: change.server_admin,
                            ..user()
                        }))
                    },
                ),
            )
            .route(
                "/api/v1/server/users/{id}/password-reset",
                post(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok((
                        StatusCode::CREATED,
                        Json(ResetLink {
                            token: "pwr_new".to_owned(),
                            email: "bob@example.com".to_owned(),
                            expires_at: Timestamp::UNIX_EPOCH,
                            emailed: true,
                        }),
                    ))
                }),
            )
            .route(
                "/api/v1/server/jobs",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(Vec::<FailedJob>::new()))
                }),
            )
    }

    #[tokio::test]
    async fn server_administrators_read_and_change_the_server() {
        let api = Api::new(&serve(server_press()).await).unwrap();
        let bob = Uuid::from_u128(2);

        assert!(api.me("pws_ann").await.unwrap().server_admin);
        assert_eq!(api.server_overview("pws_ann").await.unwrap().users, 3);
        assert_eq!(
            api.server_organizations("pws_ann").await.unwrap(),
            Vec::<ServerOrganization>::new()
        );
        let created = api
            .create_organization(
                "pws_ann",
                &NewOrganization {
                    name: "Second Press".to_owned(),
                    administrator: "dee@example.com".to_owned(),
                },
            )
            .await
            .unwrap();
        assert_eq!(created.invite.token, "pwi_first");
        assert_eq!(api.server_users("pws_ann").await.unwrap()[0].name, "Bob");
        assert!(
            api.change_server_role("pws_ann", bob, true)
                .await
                .unwrap()
                .server_admin
        );
        assert_eq!(
            api.create_reset_link("pws_ann", bob).await.unwrap().token,
            "pwr_new"
        );
        assert_eq!(
            api.failed_jobs("pws_ann").await.unwrap(),
            Vec::<FailedJob>::new()
        );
        assert!(api.me("pws_bob").await.is_err());
        assert!(api.server_overview("pws_bob").await.is_err());
    }

    fn main_document() -> Document {
        Document {
            id: MAIN,
            project_id: NOTES,
            path: "main.typ".to_owned(),
        }
    }

    async fn fake_sign_in(
        Json(request): Json<SignIn>,
    ) -> Result<(StatusCode, Json<SignedIn>), (StatusCode, Json<ApiError>)> {
        let refusal = |code: &str, message: &str| {
            (
                StatusCode::UNAUTHORIZED,
                Json(ApiError {
                    code: code.to_owned(),
                    message: message.to_owned(),
                }),
            )
        };
        if request.code.as_deref() == Some("000000") {
            return Err(refusal("wrong_code", "The code is not correct."));
        }
        if request.password != "correct horse battery" {
            return Err(refusal(
                "wrong_credentials",
                "The email address or the password is not correct.",
            ));
        }
        Ok((
            StatusCode::CREATED,
            Json(SignedIn {
                token: "pws_ann".to_owned(),
                session: Session {
                    id: Uuid::nil(),
                    device: request.device,
                    created_at: Timestamp::UNIX_EPOCH,
                    last_used_at: Timestamp::UNIX_EPOCH,
                    current: true,
                },
                user_name: "Ann".to_owned(),
            }),
        ))
    }

    fn notes(organization_id: Uuid, name: &str) -> Project {
        Project {
            id: NOTES,
            organization_id,
            name: name.to_owned(),
            draft: None,
        }
    }

    fn press() -> Router {
        Router::new()
            .route("/api/v1/sessions", post(fake_sign_in))
            .route(
                "/api/v1/organizations",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![Membership {
                        organization_id: PRESS,
                        name: "Field Press".to_owned(),
                        role: Role::Member,
                        role_name: None,
                        permissions: None,
                    }]))
                }),
            )
            .route(
                "/api/v1/organizations/{id}/projects",
                get(|headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![notes(id, "Field Notes")]))
                })
                .post(
                    |headers: HeaderMap, Path(id): Path<Uuid>, Json(new): Json<NewProject>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok((StatusCode::CREATED, Json(notes(id, &new.name))))
                    },
                ),
            )
            .route(
                "/api/v1/organizations/{id}/stages",
                get(|headers: HeaderMap, Path(_): Path<Uuid>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![ProjectStage {
                        project_id: NOTES,
                        stage: Stage::Proofs,
                        due_date: None,
                        updated_at: Timestamp::UNIX_EPOCH,
                    }]))
                }),
            )
            .route(
                "/api/v1/projects/{id}/stage",
                put(
                    |headers: HeaderMap, Path(id): Path<Uuid>, Json(change): Json<StageChange>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok(Json(ProjectStage {
                            project_id: id,
                            stage: change.stage,
                            due_date: change.due_date,
                            updated_at: Timestamp::UNIX_EPOCH,
                        }))
                    },
                ),
            )
            .route(
                "/api/v1/projects/{id}/documents",
                get(|headers: HeaderMap, Path(_): Path<Uuid>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![main_document()]))
                })
                .post(
                    |headers: HeaderMap,
                     Path(project): Path<Uuid>,
                     Json(request): Json<NewDocument>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok((
                            StatusCode::CREATED,
                            Json(Document {
                                id: MAIN,
                                project_id: project,
                                path: request.path,
                            }),
                        ))
                    },
                ),
            )
    }

    fn task(id: Uuid, project: Uuid, title: &str, state: TaskState) -> Task {
        Task {
            id,
            project_id: project,
            title: title.to_owned(),
            description: String::new(),
            state,
            assignee_id: None,
            due_date: None,
            created_by: None,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            number: 1,
            comment_count: 0,
            checklist: Some(Vec::new()),
        }
    }

    fn task_comment(text: &str) -> presswork_api::Comment {
        presswork_api::Comment {
            id: Uuid::from_u128(9),
            author_id: None,
            author_name: "Ann".to_owned(),
            text: text.to_owned(),
            created_at: jiff::Timestamp::UNIX_EPOCH,
        }
    }

    fn tasks_press() -> Router {
        Router::new()
            .route(
                "/api/v1/projects/{id}/tasks",
                get(|headers: HeaderMap, Path(project): Path<Uuid>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![task(
                        Uuid::from_u128(5),
                        project,
                        "Proof the cover",
                        TaskState::ToDo,
                    )]))
                })
                .post(
                    |headers: HeaderMap, Path(project): Path<Uuid>, Json(new): Json<NewTask>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok((
                            StatusCode::CREATED,
                            Json(task(Uuid::from_u128(6), project, &new.title, TaskState::ToDo)),
                        ))
                    },
                ),
            )
            .route(
                "/api/v1/tasks",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![presswork_api::AssignedTask {
                        organization_id: Uuid::from_u128(1),
                        organization_name: "Field Press".to_owned(),
                        project_name: "Field Notes".to_owned(),
                        task: task(
                            Uuid::from_u128(5),
                            NOTES,
                            "Proof the cover",
                            TaskState::ToDo,
                        ),
                    }]))
                }),
            )
            .route(
                "/api/v1/tasks/{id}",
                axum::routing::patch(
                    |headers: HeaderMap, Path(id): Path<Uuid>, Json(change): Json<TaskChange>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        let state = change.state.unwrap_or(TaskState::ToDo);
                        Ok(Json(task(id, NOTES, "Print", state)))
                    },
                )
                .delete(|headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    if id == NOTES {
                        return Err((
                            StatusCode::NOT_FOUND,
                            Json(ApiError {
                                code: "not_found".to_owned(),
                                message: "The object does not exist.".to_owned(),
                            }),
                        ));
                    }
                    Ok(StatusCode::NO_CONTENT)
                }),
            )
            .route(
                "/api/v1/tasks/{id}/comments",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![task_comment("Which width?")]))
                })
                .post(
                    |headers: HeaderMap, Json(new): Json<NewComment>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok((StatusCode::CREATED, Json(task_comment(&new.text))))
                    },
                ),
            )
    }

    #[tokio::test]
    async fn tasks_come_from_their_project() {
        let api = Api::new(&serve(tasks_press()).await).unwrap();

        let tasks = api.tasks("pws_ann", NOTES).await.unwrap();

        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "Proof the cover");
        assert_eq!(tasks[0].project_id, NOTES);
    }

    #[tokio::test]
    async fn the_status_of_the_books_is_for_the_day_of_the_user() {
        let press = Router::new().route(
            "/api/v1/book-status",
            get(async |headers: HeaderMap, uri: Uri| {
                if !signed_in(&headers) || uri.query() != Some("today=2026-12-30") {
                    return Err(refused());
                }
                Ok(Json([BookStatus {
                    project_id: NOTES,
                    stage: Stage::Proofs,
                    stage_due_date: None,
                    tasks: 4,
                    tasks_done: 1,
                    tasks_late: 1,
                    next_task: None,
                    open_tickets: 2,
                    changed_at: None,
                    changed_by: None,
                }]))
            }),
        );
        let api = Api::new(&serve(press).await).unwrap();

        let books = api
            .book_status("pws_ann", jiff::civil::date(2026, 12, 30))
            .await
            .unwrap();

        assert_eq!(books.len(), 1);
        assert_eq!((books[0].project_id, books[0].tasks), (NOTES, 4));
    }

    #[tokio::test]
    async fn the_tasks_of_the_user_come_with_their_projects() {
        let api = Api::new(&serve(tasks_press()).await).unwrap();

        let assigned = api.assigned_tasks("pws_ann").await.unwrap();

        assert_eq!(assigned.len(), 1);
        assert_eq!(assigned[0].project_name, "Field Notes");
        assert_eq!(assigned[0].organization_name, "Field Press");
        assert_eq!(assigned[0].task.title, "Proof the cover");
    }

    #[tokio::test]
    async fn a_comment_goes_to_its_task_and_comes_back_in_the_list() {
        let api = Api::new(&serve(tasks_press()).await).unwrap();
        let cover = Uuid::from_u128(5);

        let sent = api
            .comment_task("pws_ann", cover, "Which width?")
            .await
            .unwrap();
        let comments = api.task_comments("pws_ann", cover).await.unwrap();

        assert_eq!(sent.text, "Which width?");
        assert_eq!(comments, [sent]);
    }

    #[tokio::test]
    async fn a_task_that_is_gone_already_counts_as_deleted() {
        let api = Api::new(&serve(tasks_press()).await).unwrap();

        api.delete_task("pws_ann", Uuid::from_u128(5))
            .await
            .unwrap();
        api.delete_task("pws_ann", NOTES).await.unwrap();

        assert!(api.delete_task("pws_bob", NOTES).await.is_err());
    }

    #[tokio::test]
    async fn a_new_task_can_be_done() {
        let api = Api::new(&serve(tasks_press()).await).unwrap();

        let new = api
            .create_task(
                "pws_ann",
                NOTES,
                &NewTask {
                    title: "Print".to_owned(),
                    ..NewTask::default()
                },
            )
            .await
            .unwrap();
        let done = api
            .update_task(
                "pws_ann",
                new.id,
                &TaskChange {
                    state: Some(TaskState::Done),
                    ..TaskChange::default()
                },
            )
            .await
            .unwrap();

        assert_eq!(new.title, "Print");
        assert_eq!(done.id, new.id);
        assert_eq!(done.state, TaskState::Done);
    }

    fn ticket(id: Uuid, document: Uuid, texts: &[&str], state: TicketState) -> Ticket {
        Ticket {
            id,
            document_id: document,
            anchor: Anchor {
                start: vec![1],
                end: vec![2],
                quote: "fourtwelve".to_owned(),
            },
            state,
            created_by: None,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            comments: texts
                .iter()
                .map(|text| Comment {
                    id: Uuid::nil(),
                    author_id: None,
                    author_name: "Ann".to_owned(),
                    text: (*text).to_owned(),
                    created_at: Timestamp::UNIX_EPOCH,
                })
                .collect(),
            assignee: None,
            number: 1,
        }
    }

    fn tickets_press() -> Router {
        const QUERY: Uuid = Uuid::from_u128(8);
        Router::new()
            .route(
                "/api/v1/projects/{id}/tickets",
                get(|headers: HeaderMap, Path(project): Path<Uuid>| async move {
                    if !signed_in(&headers) || project != NOTES {
                        return Err(refused());
                    }
                    Ok(Json(vec![ticket(QUERY, MAIN, &["Which?"], TicketState::Open)]))
                }),
            )
            .route(
                "/api/v1/tickets",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![AssignedTicket {
                        organization_id: Uuid::from_u128(1),
                        organization_name: "Field Press".to_owned(),
                        project_id: NOTES,
                        project_name: "Field Notes".to_owned(),
                        path: "main.typ".to_owned(),
                        ticket: ticket(QUERY, MAIN, &["Which?"], TicketState::Open),
                    }]))
                }),
            )
            .route(
                "/api/v1/documents/{id}/tickets",
                get(|headers: HeaderMap, Path(document): Path<Uuid>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![ticket(QUERY, document, &["Which?"], TicketState::Open)]))
                })
                .post(
                    |headers: HeaderMap, Path(document): Path<Uuid>, Json(new): Json<NewTicket>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok((
                            StatusCode::CREATED,
                            Json(Ticket {
                                anchor: new.anchor,
                                ..ticket(QUERY, document, &[new.text.as_str()], TicketState::Open)
                            }),
                        ))
                    },
                ),
            )
            .route(
                "/api/v1/tickets/{id}/comments",
                post(
                    |headers: HeaderMap, Path(id): Path<Uuid>, Json(new): Json<NewComment>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok((
                            StatusCode::CREATED,
                            Json(ticket(id, MAIN, &["Which?", new.text.as_str()], TicketState::Open)),
                        ))
                    },
                ),
            )
            .route(
                "/api/v1/tickets/{id}",
                axum::routing::patch(
                    |headers: HeaderMap, Path(id): Path<Uuid>, Json(change): Json<TicketChange>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        let state = change.state.unwrap_or(TicketState::Open);
                        let assignee = match change.assignee_id {
                            Patch::Set(id) => Some(Member {
                                id,
                                name: "Bob".to_owned(),
                            }),
                            Patch::Keep | Patch::Clear => None,
                        };
                        Ok(Json(Ticket {
                            assignee,
                            ..ticket(id, MAIN, &["Which?"], state)
                        }))
                    },
                ),
            )
    }

    fn notification(id: Uuid, read: bool) -> Notification {
        Notification {
            id,
            kind: NotificationKind::Assigned,
            ticket_id: Uuid::from_u128(8),
            document_id: MAIN,
            project_id: NOTES,
            path: "main.typ".to_owned(),
            quote: "fourtwelve".to_owned(),
            actor_id: None,
            actor_name: "Bob".to_owned(),
            excerpt: String::new(),
            created_at: Timestamp::UNIX_EPOCH,
            read,
            chat: None,
            task: None,
            proof: None,
            annotation: None,
            permission: None,
        }
    }

    fn channel(name: &str, general: bool) -> Channel {
        Channel {
            id: Uuid::from_u128(if general { 40 } else { 41 }),
            organization_id: PRESS,
            name: name.to_owned(),
            general,
            created_at: Timestamp::UNIX_EPOCH,
            direct: false,
            private: false,
            members: Vec::new(),
        }
    }

    #[tokio::test]
    async fn the_channels_of_an_organization_are_listed_and_made() {
        let api = Api::new(&serve(inbox_press()).await).unwrap();

        let listed = api.channels("pws_ann", PRESS).await.unwrap();
        let made = api
            .create_channel("pws_ann", PRESS, "proofs", true)
            .await
            .unwrap();

        assert_eq!(listed, [channel("general", true)]);
        assert_eq!(made.name, "proofs");
        assert!(made.private);
        assert!(api.channels("pws_bob", PRESS).await.is_err());
        assert!(
            api.create_channel("pws_ann", NOTES, "x", false)
                .await
                .is_err()
        );
        let direct = api
            .direct_channel("pws_ann", PRESS, &[Uuid::from_u128(2)])
            .await
            .unwrap();
        assert!(direct.direct);
        assert_eq!(direct.members[0].id, Uuid::from_u128(2));
        let grown = api
            .add_channel_members("pws_ann", made.id, &[Uuid::from_u128(3)])
            .await
            .unwrap();
        assert_eq!(grown.members[0].id, Uuid::from_u128(3));
        assert!(
            api.add_channel_members("pws_bob", made.id, &[])
                .await
                .is_err()
        );
        api.remove_channel_member("pws_ann", made.id, Uuid::from_u128(3))
            .await
            .unwrap();
        let said = api
            .post_chat_message("pws_ann", made.id, "Ready.", Some(Uuid::from_u128(7)))
            .await
            .unwrap();
        assert_eq!(
            (said.channel, said.text.as_str(), said.reply_to),
            (made.id, "Ready.", Some(Uuid::from_u128(7)))
        );
        assert!(
            api.post_chat_message("pws_bob", made.id, "Ready.", None)
                .await
                .is_err()
        );
        assert!(
            api.remove_channel_member("pws_bob", made.id, Uuid::from_u128(3))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn a_chat_file_goes_up_and_comes_back() {
        let api = Api::new(&serve(chat_file_routes()).await).unwrap();
        let channel = Uuid::from_u128(41);

        let shared = api
            .share_chat_file(
                "pws_ann",
                channel,
                "proofs é.pdf",
                "application/pdf",
                b"%PDF".to_vec(),
                Some(Uuid::from_u128(7)),
            )
            .await
            .unwrap();

        let file = shared.file.clone().unwrap();
        assert_eq!(
            (file.name.as_str(), file.media_type.as_str(), file.size),
            ("proofs é.pdf", "application/pdf", 4)
        );
        assert_eq!(
            (shared.channel, shared.reply_to),
            (channel, Some(Uuid::from_u128(7)))
        );
        assert_eq!(api.chat_file("pws_ann", file.id).await.unwrap(), b"%PDF");
        assert!(api.chat_file("pws_bob", file.id).await.is_err());
        assert!(
            api.share_chat_file("pws_bob", channel, "a.txt", "text/plain", Vec::new(), None)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn a_proof_goes_up_page_by_page_and_its_comments_come_back() {
        let api = Api::new(&serve(proof_routes()).await).unwrap();
        let (project, proof) = (Uuid::from_u128(2), Uuid::from_u128(70));
        let new = NewProof {
            title: "First proof".to_owned(),
            days: 30,
            pages: vec!["Paper".to_owned()],
        };

        let made = api.create_proof("pws_ann", project, &new).await.unwrap();

        assert_eq!((made.proof.id, made.proof.page_count), (proof, 1));
        assert_eq!(
            api.proof_link(&made.token),
            format!("{}/proofs/pwp_abc", api.server())
        );
        let image = b"\x89PNG".to_vec();
        api.put_proof_page("pws_ann", proof, 1, image.clone())
            .await
            .unwrap();
        assert!(
            api.put_proof_page("pws_bob", proof, 1, image)
                .await
                .is_err()
        );
        assert_eq!(api.proofs("pws_ann", project).await.unwrap().len(), 1);
        let comments = api.proof_comments("pws_ann", proof).await.unwrap();
        assert_eq!(comments[0].text, "A wide space.");
        api.close_proof("pws_ann", proof).await.unwrap();
        assert!(api.close_proof("pws_bob", proof).await.is_err());
    }

    fn sent_proof(title: String, pages: usize) -> Proof {
        Proof {
            id: Uuid::from_u128(70),
            project_id: Uuid::from_u128(2),
            title,
            created_by: None,
            created_by_name: "Ann".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
            expires_at: Timestamp::UNIX_EPOCH,
            open: true,
            page_count: i64::try_from(pages).unwrap(),
            comment_count: 0,
        }
    }

    fn proof_routes() -> Router {
        Router::new()
            .route(
                "/api/v1/projects/{id}/proofs",
                get(|| async { Json(vec![sent_proof("First proof".to_owned(), 1)]) }).post(
                    |Json(new): Json<NewProof>| async move {
                        Json(CreatedProof {
                            proof: sent_proof(new.title, new.pages.len()),
                            token: "pwp_abc".to_owned(),
                        })
                    },
                ),
            )
            .route(
                "/api/v1/proofs/{id}/pages/{page}",
                axum::routing::put(|headers: HeaderMap, body: Bytes| async move {
                    if signed_in(&headers) && headers["content-type"] == "image/png" {
                        assert_eq!(&body[..], b"\x89PNG");
                        return Ok(StatusCode::NO_CONTENT);
                    }
                    Err(refused())
                }),
            )
            .route(
                "/api/v1/proofs/{id}",
                axum::routing::delete(|headers: HeaderMap| async move {
                    if signed_in(&headers) {
                        return Ok(StatusCode::NO_CONTENT);
                    }
                    Err(refused())
                }),
            )
            .route(
                "/api/v1/proofs/{id}/comments",
                get(|| async {
                    Json(vec![ProofComment {
                        id: Uuid::from_u128(71),
                        page: 1,
                        x: Some(0.25),
                        y: Some(0.5),
                        author_name: "Cleo".to_owned(),
                        text: "A wide space.".to_owned(),
                        created_at: Timestamp::UNIX_EPOCH,
                    }])
                }),
            )
    }

    fn chat_file_routes() -> Router {
        Router::new()
            .route(
                "/api/v1/channels/{id}/files",
                post(
                    |headers: HeaderMap,
                     Path(id): Path<Uuid>,
                     Query(query): Query<HashMap<String, String>>,
                     body: Bytes| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        let name = query.get("name").cloned().unwrap_or_default();
                        let media_type = headers
                            .get("content-type")
                            .and_then(|value| value.to_str().ok())
                            .unwrap_or_default()
                            .to_owned();
                        Ok((
                            StatusCode::CREATED,
                            Json(presswork_api::live::ChatMessage {
                                id: Uuid::from_u128(50),
                                organization: PRESS,
                                author: Uuid::from_u128(1),
                                author_name: "Ann".to_owned(),
                                text: name.clone(),
                                sent_at: Timestamp::UNIX_EPOCH,
                                channel: id,
                                reply_to: query.get("reply_to").map(|reply| reply.parse().unwrap()),
                                replies: 0,
                                file: Some(presswork_api::live::ChatFile {
                                    id: Uuid::from_u128(60),
                                    name,
                                    media_type,
                                    size: u64::try_from(body.len()).unwrap(),
                                }),
                            }),
                        ))
                    },
                ),
            )
            .route(
                "/api/v1/chat-files/{id}",
                get(|headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if !signed_in(&headers) || id != Uuid::from_u128(60) {
                        return Err(refused());
                    }
                    Ok(Bytes::from_static(b"%PDF"))
                }),
            )
    }

    fn chat_routes() -> Router {
        Router::new()
            .route(
                "/api/v1/channels/{id}/messages",
                post(|headers: HeaderMap, Path(id): Path<Uuid>, Json(new): Json<NewChatMessage>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok((StatusCode::CREATED, Json(presswork_api::live::ChatMessage {
                        id: Uuid::from_u128(50),
                        organization: PRESS,
                        author: Uuid::from_u128(1),
                        author_name: "Ann".to_owned(),
                        text: new.text,
                        sent_at: Timestamp::UNIX_EPOCH,
                        channel: id,
                        reply_to: new.reply_to,
                        replies: 0,
                        file: None,
                    })))
                }),
            )
            .route(
                "/api/v1/channels/{id}/members/{user}",
                axum::routing::delete(|headers: HeaderMap| async move {
                    if signed_in(&headers) {
                        Ok(StatusCode::NO_CONTENT)
                    } else {
                        Err(refused())
                    }
                }),
            )
            .route(
                "/api/v1/organizations/{id}/channels",
                get(|headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if !signed_in(&headers) || id != PRESS {
                        return Err(refused());
                    }
                    Ok(Json(vec![channel("general", true)]))
                })
                .post(
                    |headers: HeaderMap, Path(id): Path<Uuid>, Json(new): Json<NewChannel>| async move {
                        if !signed_in(&headers) || id != PRESS {
                            return Err(refused());
                        }
                        Ok((StatusCode::CREATED, Json(Channel { private: new.private, ..channel(&new.name, false) })))
                    },
                ),
            )
            .route(
                "/api/v1/channels/{id}/members",
                post(|headers: HeaderMap, Path(id): Path<Uuid>, Json(new): Json<NewChannelMembers>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(Channel {
                        id,
                        private: true,
                        members: new.members.iter().map(|id| Member { id: *id, name: "Cy".to_owned() }).collect(),
                        ..channel("proofs", false)
                    }))
                }),
            )
            .route(
                "/api/v1/organizations/{id}/direct-channels",
                post(|headers: HeaderMap, Path(id): Path<Uuid>, Json(new): Json<NewDirectChannel>| async move {
                    if !signed_in(&headers) || id != PRESS {
                        return Err(refused());
                    }
                    Ok((StatusCode::CREATED, Json(Channel {
                        direct: true,
                        members: new.members.iter().map(|id| Member { id: *id, name: "Bob".to_owned() }).collect(),
                        ..channel("Bob", false)
                    })))
                }),
            )
    }

    fn inbox_press() -> Router {
        let read = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Uuid>::new()));
        let marked = std::sync::Arc::clone(&read);
        Router::new()
            .route(
                "/api/v1/organizations/{id}/members",
                get(|headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if !signed_in(&headers) || id != PRESS {
                        return Err(refused());
                    }
                    Ok(Json(vec![Member {
                        id: Uuid::from_u128(2),
                        name: "Bob".to_owned(),
                    }]))
                }),
            )
            .merge(chat_routes())
            .route(
                "/api/v1/organizations/{id}/numbers/{number}",
                get(
                    |headers: HeaderMap, Path((id, number)): Path<(Uuid, i64)>| async move {
                        if !signed_in(&headers) || id != PRESS || number != 12 {
                            return Err(refused());
                        }
                        Ok(Json(Reference {
                            number,
                            target: presswork_api::ReferenceTarget::Ticket {
                                ticket: Box::new(ticket(
                                    Uuid::from_u128(8),
                                    MAIN,
                                    &["Which?"],
                                    TicketState::Open,
                                )),
                                project_id: NOTES,
                                path: "main.typ".to_owned(),
                            },
                            backlinks: Vec::new(),
                            mentions: Vec::new(),
                        }))
                    },
                ),
            )
            .route(
                "/api/v1/notifications",
                get(
                    move |headers: HeaderMap, Query(query): Query<HashMap<String, String>>| async move {
                    if !signed_in(&headers) || query.get("chat").map(String::as_str) != Some("true") {
                        return Err(refused());
                    }
                    let id = Uuid::from_u128(30);
                    let read = read.lock().unwrap().contains(&id);
                    Ok(Json(vec![notification(id, read)]))
                },
                ),
            )
            .route(
                "/api/v1/notifications/read",
                post(
                    move |headers: HeaderMap, Json(request): Json<ReadNotifications>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        marked.lock().unwrap().extend(request.ids);
                        Ok(StatusCode::NO_CONTENT)
                    },
                ),
            )
    }

    fn organization_member(role: Role) -> OrganizationMember {
        OrganizationMember {
            id: Uuid::from_u128(2),
            name: "Bob".to_owned(),
            email: "bob@example.com".to_owned(),
            role,
            joined_at: Timestamp::UNIX_EPOCH,
            role_id: None,
        }
    }

    fn overview_press() -> Router {
        Router::new().route(
            "/api/v1/organizations/{id}/overview",
            get(|headers: HeaderMap, Path(id): Path<Uuid>| async move {
                if !signed_in(&headers) || id != PRESS {
                    return Err(refused());
                }
                Ok(Json(OrganizationOverview {
                    members: 3,
                    ..OrganizationOverview::default()
                }))
            }),
        )
    }

    fn admin_press() -> Router {
        let path = "/api/v1/organizations/{id}/memberships/{user}";
        overview_press()
            .route(
                "/api/v1/organizations/{id}/audit",                get(|headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if !signed_in(&headers) || id != PRESS {
                        return Err(refused());
                    }
                    Ok(Json(vec![AuditEvent {
                        id: Uuid::from_u128(50),
                        action: presswork_api::AuditAction::RoleChanged,
                        actor_id: None,
                        actor_name: Some("Ann".to_owned()),
                        subject: "Bob".to_owned(),
                        detail: "administrator".to_owned(),
                        created_at: Timestamp::UNIX_EPOCH,
                    }]))
                }),
            )
            .route(
                "/api/v1/organizations/{id}/memberships",                get(|headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if !signed_in(&headers) || id != PRESS {
                        return Err(refused());
                    }
                    Ok(Json(vec![organization_member(Role::Member)]))
                }),
            )
            .route(
                path,
                axum::routing::patch(
                    |headers: HeaderMap,
                     Path((id, _)): Path<(Uuid, Uuid)>,
                     Json(change): Json<RoleChange>| async move {
                        if !signed_in(&headers) || id != PRESS {
                            return Err(refused());
                        }
                        Ok(Json(organization_member(change.role)))
                    },
                )
                .delete(
                    |headers: HeaderMap, Path((id, _)): Path<(Uuid, Uuid)>| async move {
                        if !signed_in(&headers) || id != PRESS {
                            return Err(refused());
                        }
                        Ok(StatusCode::NO_CONTENT)
                    },
                ),
            )
            .route(
                "/api/v1/organizations/{id}/invites",
                get(|headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if !signed_in(&headers) || id != PRESS {
                        return Err(refused());
                    }
                    Ok(Json(vec![PendingInvite {
                        id: Uuid::from_u128(40),
                        email: "dee@example.com".to_owned(),
                        role: Role::Member,
                        expires_at: Timestamp::UNIX_EPOCH,
                        role_id: None,
                    }]))
                })
                .post(
                    |headers: HeaderMap, Path(id): Path<Uuid>, Json(new): Json<NewInvite>| async move {
                        if !signed_in(&headers) || id != PRESS {
                            return Err(refused());
                        }
                        Ok((
                            StatusCode::CREATED,
                            Json(CreatedInvite {
                                token: "pwi_new".to_owned(),
                                email: new.email,
                                role: new.role,
                                expires_at: Timestamp::UNIX_EPOCH,
                                emailed: true,
                            }),
                        ))
                    },
                ),
            )
            .route(
                "/api/v1/organizations/{id}/invites/{invite}",
                axum::routing::delete(
                    |headers: HeaderMap, Path((id, invite)): Path<(Uuid, Uuid)>| async move {
                        if !signed_in(&headers) || id != PRESS || invite != Uuid::from_u128(40) {
                            return Err(refused());
                        }
                        Ok(StatusCode::NO_CONTENT)
                    },
                ),
            )
    }

    #[tokio::test]
    async fn administrators_manage_members_and_invites() {
        let api = Api::new(&serve(admin_press()).await).unwrap();
        let bob = Uuid::from_u128(2);

        let members = api.memberships("pws_ann", PRESS).await.unwrap();
        let events = api.audit("pws_ann", PRESS).await.unwrap();
        assert_eq!(api.overview("pws_ann", PRESS).await.unwrap().members, 3);
        assert!(api.overview("pws_bob", PRESS).await.is_err());
        assert_eq!(events[0].subject, "Bob");
        assert!(api.audit("pws_bob", PRESS).await.is_err());
        let changed = api
            .change_role(
                "pws_ann",
                PRESS,
                bob,
                RoleChange {
                    role: Role::Administrator,
                    role_id: None,
                },
            )
            .await
            .unwrap();
        api.remove_member("pws_ann", PRESS, bob).await.unwrap();
        let invites = api.invites("pws_ann", PRESS).await.unwrap();
        let created = api
            .create_invite(
                "pws_ann",
                PRESS,
                &NewInvite {
                    email: "eve@example.com".to_owned(),
                    role: Role::Member,
                    role_id: None,
                },
            )
            .await
            .unwrap();
        api.revoke_invite("pws_ann", PRESS, invites[0].id)
            .await
            .unwrap();

        assert_eq!(members, [organization_member(Role::Member)]);
        assert_eq!(changed.role, Role::Administrator);
        assert_eq!(invites[0].email, "dee@example.com");
        assert_eq!(created.token, "pwi_new");
        assert_eq!(created.email, "eve@example.com");
        assert!(api.memberships("pws_bob", PRESS).await.is_err());
        assert!(api.remove_member("pws_ann", NOTES, bob).await.is_err());
        assert!(
            api.revoke_invite("pws_ann", PRESS, Uuid::from_u128(41))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn the_members_and_the_inbox_are_read() {
        let api = Api::new(&serve(inbox_press()).await).unwrap();
        let id = Uuid::from_u128(30);

        let members = api.members("pws_ann", PRESS).await.unwrap();
        let before = api.notifications("pws_ann").await.unwrap();
        api.read_notifications("pws_ann", &[id]).await.unwrap();
        let after = api.notifications("pws_ann").await.unwrap();

        assert_eq!(members[0].name, "Bob");
        assert_eq!(before, [notification(id, false)]);
        assert_eq!(after, [notification(id, true)]);
        assert!(api.read_notifications("pws_bob", &[id]).await.is_err());
        assert!(api.members("pws_ann", NOTES).await.is_err());
        let found = api.reference("pws_ann", PRESS, 12).await.unwrap();
        assert_eq!(found.number, 12);
        assert!(api.reference("pws_ann", PRESS, 13).await.is_err());
    }

    fn permissions_press() -> Router {
        let state = |requested| PermissionState {
            permission: presswork_api::Permission::SeePrice,
            allowed: false,
            until: None,
            requested,
        };
        Router::new()
            .route(
                "/api/v1/projects/{id}/permissions",
                get(move |headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if signed_in(&headers) && id == NOTES {
                        Ok(Json(vec![state(false)]))
                    } else {
                        Err(refused())
                    }
                }),
            )
            .route(
                "/api/v1/projects/{id}/permission-requests",
                post(
                    move |headers: HeaderMap,
                          Path(id): Path<Uuid>,
                          Json(new): Json<NewPermissionRequest>| async move {
                        if signed_in(&headers) && id == NOTES && new.reason == "For the offer" {
                            Ok(Json(state(true)))
                        } else {
                            Err(refused())
                        }
                    },
                ),
            )
            .route(
                "/api/v1/permission-requests/{id}/answer",
                post(
                    |headers: HeaderMap,
                     Path(id): Path<Uuid>,
                     Json(decision): Json<PermissionDecision>| async move {
                        let is_right = decision.answer == PermissionAnswer::Week;
                        if signed_in(&headers) && id == Uuid::from_u128(70) && is_right {
                            Ok(StatusCode::NO_CONTENT)
                        } else {
                            Err(refused())
                        }
                    },
                ),
            )
    }

    #[tokio::test]
    async fn a_person_asks_for_a_permission_and_an_administrator_answers() {
        let api = Api::new(&serve(permissions_press()).await).unwrap();
        let request = NewPermissionRequest {
            permission: presswork_api::Permission::SeePrice,
            reason: "For the offer".to_owned(),
        };
        let id = Uuid::from_u128(70);

        let before = api.permissions("pws_ann", NOTES).await.unwrap();
        let after = api
            .request_permission("pws_ann", NOTES, &request)
            .await
            .unwrap();

        assert!(!before[0].requested);
        assert!(after.requested);
        let week = PermissionAnswer::Week;
        api.answer_permission_request("pws_ann", id, week)
            .await
            .unwrap();
        let wrong = api.answer_permission_request("pws_bob", id, week).await;
        assert!(wrong.is_err());
    }

    #[tokio::test]
    async fn a_ticket_opens_gets_an_answer_and_is_resolved() {
        let api = Api::new(&serve(tickets_press()).await).unwrap();
        let anchor = Anchor {
            start: vec![7, 7],
            end: vec![9],
            quote: "four".to_owned(),
        };

        let listed = api.tickets("pws_ann", MAIN).await.unwrap();
        let opened = api
            .create_ticket(
                "pws_ann",
                MAIN,
                &NewTicket {
                    anchor: anchor.clone(),
                    text: "Which?".to_owned(),
                },
            )
            .await
            .unwrap();
        let answered = api
            .comment_ticket("pws_ann", opened.id, "Twelve.")
            .await
            .unwrap();
        let resolved = api
            .change_ticket(
                "pws_ann",
                opened.id,
                &TicketChange {
                    state: Some(TicketState::Resolved),
                    ..TicketChange::default()
                },
            )
            .await
            .unwrap();
        let assigned = api
            .change_ticket(
                "pws_ann",
                opened.id,
                &TicketChange {
                    assignee_id: Patch::Set(Uuid::from_u128(2)),
                    ..TicketChange::default()
                },
            )
            .await
            .unwrap();

        assert_eq!(listed[0].document_id, MAIN);
        assert_eq!(opened.anchor, anchor);
        assert_eq!(answered.comments[1].text, "Twelve.");
        assert_eq!(resolved.state, TicketState::Resolved);
        assert_eq!(
            assigned.assignee.map(|person| person.name),
            Some("Bob".to_owned())
        );
        assert!(api.tickets("pws_bob", MAIN).await.is_err());
        let open = api.project_tickets("pws_ann", NOTES).await.unwrap();
        assert_eq!(open[0].comments[0].text, "Which?");
        assert!(api.project_tickets("pws_bob", NOTES).await.is_err());
        let mine = api.assigned_tickets("pws_ann").await.unwrap();
        assert_eq!(mine[0].path, "main.typ");
        assert_eq!(mine[0].ticket.comments[0].text, "Which?");
    }

    fn revision(id: Uuid, project: Uuid, message: &str) -> Revision {
        Revision {
            id,
            project_id: project,
            message: message.to_owned(),
            created_by: None,
            author_name: "Ann".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
        }
    }

    fn revisions_press() -> Router {
        Router::new()
            .route(
                "/api/v1/projects/{id}/revisions",
                get(|headers: HeaderMap, Path(project): Path<Uuid>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![revision(
                        Uuid::from_u128(20),
                        project,
                        "First proofs",
                    )]))
                })
                .post(
                    |headers: HeaderMap,
                     Path(project): Path<Uuid>,
                     Json(new): Json<NewRevision>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok((
                            StatusCode::CREATED,
                            Json(revision(Uuid::from_u128(21), project, &new.message)),
                        ))
                    },
                ),
            )
            .route(
                "/api/v1/revisions/{id}/documents/{document}",
                get(
                    |headers: HeaderMap, Path((id, document)): Path<(Uuid, Uuid)>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok(Json(RevisionText {
                            revision_id: id,
                            document_id: document,
                            text: "The press stopped.".to_owned(),
                        }))
                    },
                ),
            )
    }

    #[tokio::test]
    async fn revisions_are_listed_saved_and_read() {
        let api = Api::new(&serve(revisions_press()).await).unwrap();

        let listed = api.revisions("pws_ann", NOTES).await.unwrap();
        let saved = api
            .create_revision("pws_ann", NOTES, "Second proofs")
            .await
            .unwrap();
        let text = api.revision_text("pws_ann", saved.id, MAIN).await.unwrap();

        assert_eq!(listed[0].message, "First proofs");
        assert_eq!(saved.message, "Second proofs");
        assert_eq!(text.document_id, MAIN);
        assert_eq!(text.text, "The press stopped.");
        assert!(api.revisions("pws_bob", NOTES).await.is_err());
    }

    fn edits_press() -> Router {
        Router::new()
            .route(
                "/api/v1/documents/{id}/edits",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![EditStep {
                        first: 1,
                        last: 4,
                        created_by: None,
                        author_name: "Ann".to_owned(),
                        started_at: Timestamp::UNIX_EPOCH,
                        ended_at: Timestamp::UNIX_EPOCH,
                    }]))
                }),
            )
            .route(
                "/api/v1/documents/{id}/edits/{sequence}",
                get(
                    |headers: HeaderMap, Path((document, sequence)): Path<(Uuid, i64)>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok(Json(EditText {
                            document_id: document,
                            sequence,
                            text: format!("Text after {sequence}"),
                        }))
                    },
                ),
            )
    }

    #[tokio::test]
    async fn the_edit_history_and_its_texts_are_read() {
        let api = Api::new(&serve(edits_press()).await).unwrap();

        let steps = api.edits("pws_ann", MAIN).await.unwrap();
        let text = api.edit_text("pws_ann", MAIN, 4).await.unwrap();

        assert_eq!((steps[0].first, steps[0].last), (1, 4));
        assert_eq!(text.document_id, MAIN);
        assert_eq!(text.text, "Text after 4");
        assert!(api.edits("pws_bob", MAIN).await.is_err());
    }

    const FIELD_NOTES: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0010);

    fn edition(id: Uuid, standard: bool, file: Option<LibraryFile>) -> Edition {
        Edition {
            id,
            year: None,
            publisher: String::new(),
            language: String::new(),
            translators: Vec::new(),
            standard,
            corrections: Vec::new(),
            file,
        }
    }

    fn work(id: Uuid, key: &str, title: &str, editions: Vec<Edition>) -> Work {
        Work {
            id,
            organization_id: PRESS,
            key: key.to_owned(),
            title: title.to_owned(),
            creators: Vec::new(),
            entry: String::new(),
            editions,
        }
    }

    fn library_press() -> Router {
        Router::new()
            .route(
                "/api/v1/organizations/{id}/works",
                get(|headers: HeaderMap, Path(_): Path<Uuid>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![work(
                        FIELD_NOTES,
                        "field-notes",
                        "Field Notes",
                        Vec::new(),
                    )]))
                })
                .post(
                    |headers: HeaderMap, Path(_): Path<Uuid>, Json(new): Json<NewWork>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        let first = edition(Uuid::from_u128(21), true, None);
                        Ok((
                            StatusCode::CREATED,
                            Json(work(Uuid::from_u128(11), &new.key, &new.title, vec![first])),
                        ))
                    },
                ),
            )
            .merge(edition_routes())
            .route(
                "/api/v1/organizations/{id}/library/search",
                get(
                    |headers: HeaderMap,
                     Path(_): Path<Uuid>,
                     Query(query): Query<HashMap<String, String>>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        Ok(Json(vec![SearchHit {
                            work_id: FIELD_NOTES,
                            edition_id: Uuid::from_u128(21),
                            key: "field-notes".to_owned(),
                            title: "Field Notes".to_owned(),
                            page: 3,
                            label: "iii".to_owned(),
                            snippet: query.get("q").cloned().unwrap_or_default(),
                            standard: true,
                        }]))
                    },
                ),
            )
    }

    fn edition_routes() -> Router {
        Router::new()
            .route(
                "/api/v1/editions/{id}/page-map",
                put(
                    |headers: HeaderMap, Path(id): Path<Uuid>, Json(map): Json<PageMap>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        let mut corrected = edition(id, true, None);
                        corrected.corrections = map.corrections;
                        Ok(Json(work(
                            Uuid::from_u128(11),
                            "atlas",
                            "Atlas",
                            vec![corrected],
                        )))
                    },
                ),
            )
            .route(
                "/api/v1/works/{id}/editions",
                post(
                    |headers: HeaderMap, Path(_): Path<Uuid>, Json(new): Json<NewEdition>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        let mut added = edition(Uuid::from_u128(22), false, None);
                        added.year = new.year;
                        Ok((StatusCode::CREATED, Json(added)))
                    },
                ),
            )
            .route(
                "/api/v1/editions/{id}/standard",
                post(|headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(work(
                        Uuid::from_u128(11),
                        "atlas",
                        "Atlas",
                        vec![edition(id, true, None)],
                    )))
                }),
            )
            .route(
                "/api/v1/editions/{id}/file",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(b"%PDF-1.7".to_vec())
                })
                .put(
                    |headers: HeaderMap, Path(id): Path<Uuid>, body: Bytes| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        let pdf = headers
                            .get("content-type")
                            .and_then(|value| value.to_str().ok())
                            == Some("application/pdf");
                        let file = LibraryFile {
                            size: u64::try_from(body.len()).unwrap(),
                            pages: u32::from(pdf),
                            pages_with_text: 0,
                            state: FileState::Reading,
                            problem: None,
                        };
                        Ok((
                            StatusCode::ACCEPTED,
                            Json(work(
                                Uuid::from_u128(11),
                                "atlas",
                                "Atlas",
                                vec![edition(id, true, Some(file))],
                            )),
                        ))
                    },
                ),
            )
    }

    #[tokio::test]
    async fn the_library_gives_works_files_and_pages() {
        let api = Api::new(&serve(library_press()).await).unwrap();

        let works = api.works("pws_ann", PRESS).await.unwrap();
        let new = api
            .create_work(
                "pws_ann",
                PRESS,
                &NewWork {
                    key: "atlas".to_owned(),
                    title: "Atlas".to_owned(),
                    ..NewWork::default()
                },
            )
            .await
            .unwrap();
        let uploaded = api
            .upload_file("pws_ann", new.editions[0].id, b"%PDF-1.7".to_vec())
            .await
            .unwrap();
        let added = api
            .add_edition(
                "pws_ann",
                new.id,
                &NewEdition {
                    year: Some(1922),
                    ..NewEdition::default()
                },
            )
            .await
            .unwrap();
        let changed = api.set_standard("pws_ann", added.id).await.unwrap();
        let correction = PageRange {
            first_page: 15,
            style: LabelStyle::Arabic,
            prefix: String::new(),
            start: 1,
        };
        let corrected = api
            .set_page_map("pws_ann", added.id, vec![correction.clone()])
            .await
            .unwrap();
        let hits = api
            .search("pws_ann", PRESS, "good paper & ink")
            .await
            .unwrap();

        let edition = new.editions[0].id;
        assert_eq!(
            api.library_file("pws_ann", edition).await.unwrap(),
            b"%PDF-1.7"
        );
        assert!(api.library_file("pws_bob", edition).await.is_err());
        assert_eq!(works[0].key, "field-notes");
        assert_eq!((new.key.as_str(), new.title.as_str()), ("atlas", "Atlas"));
        assert_eq!(
            uploaded.editions[0].file,
            Some(LibraryFile {
                size: 8,
                pages: 1,
                pages_with_text: 0,
                state: FileState::Reading,
                problem: None,
            })
        );
        assert_eq!((added.year, added.standard), (Some(1922), false));
        assert_eq!(changed.standard_edition().unwrap().id, added.id);
        assert_eq!(corrected.editions[0].corrections, [correction]);
        assert_eq!(hits[0].page, 3);
        assert_eq!(hits[0].snippet, "good paper & ink");
    }

    #[test]
    fn a_server_address_needs_http_or_https() {
        assert!(matches!(
            Api::new("press.example.com"),
            Err(ClientError::Address)
        ));
        assert_eq!(
            Api::new("https://press.example.com/").unwrap().server(),
            "https://press.example.com"
        );
    }

    fn session(id: u128, current: bool) -> Session {
        Session {
            id: Uuid::from_u128(id),
            device: "Laptop".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
            last_used_at: Timestamp::UNIX_EPOCH,
            current,
        }
    }

    #[tokio::test]
    async fn sign_out_ends_only_the_current_session() {
        let ended = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let record = ended.clone();
        let router = Router::new()
            .route(
                "/api/v1/sessions",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![session(1, false), session(2, true)]))
                }),
            )
            .route(
                "/api/v1/sessions/{id}",
                axum::routing::delete(move |headers: HeaderMap, Path(id): Path<Uuid>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    record.lock().unwrap().push(id);
                    Ok(StatusCode::NO_CONTENT)
                }),
            );
        let api = Api::new(&serve(router).await).unwrap();

        api.sign_out("pws_ann").await.unwrap();
        let old = api.sign_out("pws_old").await;

        assert_eq!(*ended.lock().unwrap(), [Uuid::from_u128(2)]);
        assert!(
            matches!(&old, Err(ClientError::Refused { code, .. }) if code == "unauthenticated"),
            "{old:?}"
        );
    }

    fn ci_token() -> AccessToken {
        AccessToken {
            id: Uuid::from_u128(7),
            name: "CI".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
            expires_at: Some("2027-03-01T00:00:00Z".parse().unwrap()),
            last_used_at: None,
        }
    }

    #[tokio::test]
    async fn the_account_lists_and_ends_sessions_and_access_tokens() {
        let ended = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (sessions_ended, tokens_ended) = (ended.clone(), ended.clone());
        let router = Router::new()
            .route(
                "/api/v1/sessions",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![session(1, false), session(2, true)]))
                }),
            )
            .route(
                "/api/v1/sessions/{id}",
                axum::routing::delete(move |Path(id): Path<Uuid>| async move {
                    sessions_ended.lock().unwrap().push(("session", id));
                    StatusCode::NO_CONTENT
                }),
            )
            .route(
                "/api/v1/access-tokens",
                get(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(vec![ci_token()]))
                })
                .post(|Json(new): Json<NewAccessToken>| async move {
                    let mut access_token = ci_token();
                    access_token.name = new.name;
                    access_token.expires_at = new.expires_at;
                    (
                        StatusCode::CREATED,
                        Json(CreatedAccessToken {
                            token: "pwt_new".to_owned(),
                            access_token,
                        }),
                    )
                }),
            )
            .route(
                "/api/v1/access-tokens/{id}",
                axum::routing::delete(move |Path(id): Path<Uuid>| async move {
                    tokens_ended.lock().unwrap().push(("token", id));
                    StatusCode::NO_CONTENT
                }),
            );
        let api = Api::new(&serve(router).await).unwrap();
        let expiry: Timestamp = "2027-06-01T00:00:00Z".parse().unwrap();

        let sessions = api.sessions("pws_ann").await.unwrap();
        api.end_session("pws_ann", Uuid::from_u128(1))
            .await
            .unwrap();
        let tokens = api.access_tokens("pws_ann").await.unwrap();
        let created = api
            .create_access_token("pws_ann", "Build server", Some(expiry))
            .await
            .unwrap();
        api.revoke_access_token("pws_ann", Uuid::from_u128(7))
            .await
            .unwrap();
        let old = api.access_tokens("pws_old").await;

        assert_eq!(sessions, [session(1, false), session(2, true)]);
        assert_eq!(tokens, [ci_token()]);
        assert_eq!(created.token, "pwt_new");
        assert_eq!(created.access_token.name, "Build server");
        assert_eq!(created.access_token.expires_at, Some(expiry));
        assert_eq!(
            *ended.lock().unwrap(),
            [
                ("session", Uuid::from_u128(1)),
                ("token", Uuid::from_u128(7))
            ]
        );
        assert!(
            matches!(&old, Err(ClientError::Refused { code, .. }) if code == "unauthenticated"),
            "{old:?}"
        );
    }

    #[tokio::test]
    async fn a_password_change_sends_the_current_and_the_new_password() {
        let router = Router::new().route(
            "/api/v1/me/password",
            post(
                |headers: HeaderMap, Json(change): Json<PasswordChange>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    if change.current_password != "correct horse battery" {
                        return Err((
                            StatusCode::UNAUTHORIZED,
                            Json(ApiError {
                                code: "wrong_credentials".to_owned(),
                                message: "The password is not correct.".to_owned(),
                            }),
                        ));
                    }
                    assert_eq!(change.password, "a new staple horse");
                    Ok(StatusCode::NO_CONTENT)
                },
            ),
        );
        let api = Api::new(&serve(router).await).unwrap();

        let changed = api
            .change_password("pws_ann", "correct horse battery", "a new staple horse")
            .await;
        let wrong = api
            .change_password("pws_ann", "a wrong password", "a new staple horse")
            .await;

        assert!(changed.is_ok(), "{changed:?}");
        assert!(
            matches!(&wrong, Err(ClientError::Refused { code, .. }) if code == "wrong_credentials"),
            "{wrong:?}"
        );
    }

    #[tokio::test]
    async fn a_settings_change_sends_only_the_changed_setting() {
        let router = Router::new().route(
            "/api/v1/me",
            axum::routing::patch(
                |headers: HeaderMap, Json(change): Json<MeChange>| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    assert_eq!(change.summary_email, Some(SummaryEmail::Off));
                    Ok(Json(Me {
                        id: Uuid::from_u128(1),
                        name: "Ann".to_owned(),
                        email: "ann@example.com".to_owned(),
                        server_admin: false,
                        summary_email: Some(SummaryEmail::Off),
                        two_factor: false,
                    }))
                },
            ),
        );
        let api = Api::new(&serve(router).await).unwrap();
        let change = MeChange {
            summary_email: Some(SummaryEmail::Off),
        };

        let me = api.change_me("pws_ann", &change).await.unwrap();
        let old = api.change_me("pws_old", &change).await;

        assert_eq!(me.summary_email, Some(SummaryEmail::Off));
        assert!(
            matches!(&old, Err(ClientError::Refused { code, .. }) if code == "unauthenticated"),
            "{old:?}"
        );
    }

    #[tokio::test]
    async fn sign_in_gives_the_token_of_the_new_session() {
        let api = Api::new(&serve(press()).await).unwrap();

        let signed = api
            .sign_in("ann@example.com", "correct horse battery", "Laptop", None)
            .await
            .unwrap();
        let wrong_code = api
            .sign_in(
                "ann@example.com",
                "correct horse battery",
                "Laptop",
                Some("000000"),
            )
            .await;

        assert_eq!(signed.token, "pws_ann");
        assert_eq!(signed.session.device, "Laptop");
        assert_eq!(signed.user_name, "Ann");
        assert!(
            matches!(&wrong_code, Err(ClientError::Refused { code, .. }) if code == "wrong_code"),
            "{wrong_code:?}"
        );
    }

    #[tokio::test]
    async fn two_factor_setup_turn_on_and_turn_off_send_the_code() {
        fn wrong(code: &str) -> Option<(StatusCode, Json<ApiError>)> {
            (code != "123456").then(|| {
                (
                    StatusCode::BAD_REQUEST,
                    Json(ApiError {
                        code: "invalid".to_owned(),
                        message: "The code is not correct.".to_owned(),
                    }),
                )
            })
        }
        let router = Router::new()
            .route(
                "/api/v1/me/two-factor/setup",
                post(|headers: HeaderMap| async move {
                    if !signed_in(&headers) {
                        return Err(refused());
                    }
                    Ok(Json(TwoFactorSetup {
                        secret: "GEZDGNBV".to_owned(),
                        uri: "otpauth://totp/Presswork:ann".to_owned(),
                    }))
                }),
            )
            .route(
                "/api/v1/me/two-factor",
                post(
                    |headers: HeaderMap, Json(request): Json<TwoFactorCode>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        if let Some(refusal) = wrong(&request.code) {
                            return Err(refusal);
                        }
                        Ok(Json(RecoveryCodes {
                            codes: vec!["abcde-fghij".to_owned()],
                        }))
                    },
                ),
            )
            .route(
                "/api/v1/me/two-factor/off",
                post(
                    |headers: HeaderMap, Json(request): Json<TwoFactorCode>| async move {
                        if !signed_in(&headers) {
                            return Err(refused());
                        }
                        wrong(&request.code).map_or(Ok(StatusCode::NO_CONTENT), Err)
                    },
                ),
            );
        let api = Api::new(&serve(router).await).unwrap();

        let setup = api.start_two_factor("pws_ann").await.unwrap();
        let wrong_on = api.turn_on_two_factor("pws_ann", "654321").await;
        let codes = api.turn_on_two_factor("pws_ann", " 123456 ").await.unwrap();
        let wrong_off = api.turn_off_two_factor("pws_ann", "654321").await;
        let off = api.turn_off_two_factor("pws_ann", "123456").await;

        assert_eq!(setup.secret, "GEZDGNBV");
        assert!(matches!(wrong_on, Err(ClientError::Refused { .. })));
        assert_eq!(codes.codes, ["abcde-fghij"]);
        assert!(matches!(wrong_off, Err(ClientError::Refused { .. })));
        assert!(off.is_ok(), "{off:?}");
    }

    #[tokio::test]
    async fn a_refusal_gives_the_code_of_the_server() {
        let api = Api::new(&serve(press()).await).unwrap();

        let refused = api
            .sign_in("ann@example.com", "wrong password", "Laptop", None)
            .await;
        let unauthenticated = api.organizations("pws_old").await;

        assert!(
            matches!(&refused, Err(ClientError::Refused { code, .. }) if code == "wrong_credentials"),
            "{refused:?}"
        );
        assert!(
            matches!(&unauthenticated, Err(ClientError::Refused { code, .. }) if code == "unauthenticated"),
            "{unauthenticated:?}"
        );
    }

    #[tokio::test]
    async fn lists_come_from_the_server_with_the_session() {
        let api = Api::new(&serve(press()).await).unwrap();

        let organizations = api.organizations("pws_ann").await.unwrap();
        let projects = api.projects("pws_ann", PRESS).await.unwrap();
        let documents = api.documents("pws_ann", NOTES).await.unwrap();

        assert_eq!(organizations[0].name, "Field Press");
        assert_eq!(projects[0].organization_id, PRESS);
        assert_eq!(documents, [main_document()]);
    }

    #[tokio::test]
    async fn the_stages_of_the_books_come_and_change_on_the_server() {
        let api = Api::new(&serve(press()).await).unwrap();

        let stages = api.stages("pws_ann", PRESS).await.unwrap();
        let changed = api
            .set_stage(
                "pws_ann",
                NOTES,
                &StageChange {
                    stage: Stage::Printing,
                    due_date: Some(jiff::civil::date(2027, 1, 5)),
                },
            )
            .await
            .unwrap();

        assert_eq!(stages[0].stage, Stage::Proofs);
        assert_eq!(changed.stage, Stage::Printing);
        assert_eq!(changed.due_date, Some(jiff::civil::date(2027, 1, 5)));
    }

    fn annotation(note: &str, shared: bool) -> Annotation {
        Annotation {
            id: NOTES,
            edition_id: PRESS,
            page: 2,
            areas: Vec::new(),
            quote: "Good paper".to_owned(),
            note: note.to_owned(),
            shared,
            own: true,
            author_id: None,
            author_name: "Ann".to_owned(),
            created_at: "2026-12-21T14:03:00Z".parse().unwrap(),
            replies: Vec::new(),
        }
    }

    #[tokio::test]
    async fn an_annotation_gets_and_loses_a_reply() {
        let library = Router::new()
            .route(
                "/api/v1/annotations/{id}/replies",
                post(
                    |Path(id): Path<Uuid>, Json(new): Json<NewComment>| async move {
                        assert_eq!(id, NOTES);
                        let mut answered = annotation("", true);
                        answered.replies.push(presswork_api::AnnotationReply {
                            id: MAIN,
                            author_id: None,
                            author_name: "Bob".to_owned(),
                            text: new.text,
                            own: true,
                            created_at: Timestamp::UNIX_EPOCH,
                        });
                        Json(answered)
                    },
                ),
            )
            .route(
                "/api/v1/annotations/{id}/replies/{reply}",
                axum::routing::delete(|Path(ids): Path<(Uuid, Uuid)>| async move {
                    assert_eq!(ids, (NOTES, MAIN));
                    Json(annotation("", true))
                }),
            );
        let api = Api::new(&serve(library).await).unwrap();

        let answered = api
            .reply_to_annotation("pws_ann", NOTES, "Which paper?".to_owned())
            .await
            .unwrap();
        let after = api
            .delete_annotation_reply("pws_ann", NOTES, MAIN)
            .await
            .unwrap();

        assert_eq!(answered.replies[0].text, "Which paper?");
        assert_eq!(after.replies, []);
    }

    #[tokio::test]
    async fn the_annotations_of_an_edition_come_change_and_go() {
        let library = Router::new()
            .route(
                "/api/v1/editions/{id}/annotations",
                get(|| async { Json(vec![annotation("", false)]) }).post(
                    |Json(new): Json<NewAnnotation>| async move {
                        Json(annotation(&new.note, new.shared))
                    },
                ),
            )
            .route(
                "/api/v1/annotations/{id}",
                patch(|Json(change): Json<AnnotationChange>| async move {
                    assert_eq!(change.note, None);
                    Json(annotation("", change.shared.unwrap()))
                })
                .delete(|| async { StatusCode::NO_CONTENT }),
            );
        let api = Api::new(&serve(library).await).unwrap();
        let token = "pws_ann";
        let new = NewAnnotation {
            page: 2,
            areas: Vec::new(),
            quote: "Good paper".to_owned(),
            note: "Check this.".to_owned(),
            shared: true,
        };
        let change = AnnotationChange {
            note: None,
            shared: Some(true),
        };

        let listed = api.annotations(token, PRESS).await.unwrap();
        let added = api.add_annotation(token, PRESS, &new).await.unwrap();
        let changed = api.change_annotation(token, NOTES, &change).await.unwrap();

        assert_eq!(listed, [annotation("", false)]);
        assert_eq!(added, annotation("Check this.", true));
        assert!(changed.shared);
        api.delete_annotation(token, NOTES).await.unwrap();
    }

    #[tokio::test]
    async fn the_isbns_of_an_organization_and_of_a_book_come_from_the_server() {
        #[derive(serde::Deserialize)]
        struct Part {
            taken: bool,
            words: String,
            skip: u32,
        }
        fn free(digits: &str) -> ListedIsbn {
            ListedIsbn {
                digits: digits.to_owned(),
                number: digits.to_owned(),
                book: None,
            }
        }
        let list = get(|Query(part): Query<Part>| async move {
            assert_eq!(
                (part.taken, part.words.as_str(), part.skip),
                (true, "a & b", 200)
            );
            Json(IsbnList {
                taken: 1,
                ..IsbnList::default()
            })
        });
        let add = |Json(new): Json<NewIsbns>| async move {
            assert_eq!(new.text, "978-3-16-14841");
            Json(AddedIsbns {
                added: 10,
                known: 0,
            })
        };
        let mark = |Path((_, digits)): Path<(Uuid, String)>, Json(mark): Json<IsbnMark>| async move {
            assert_eq!(mark.title, "Atlas");
            Json(free(&digits))
        };
        let remove = || async { StatusCode::NO_CONTENT };
        let own = get(|| async { Json(ProjectIsbns::default()) })
            .post(|Json(take): Json<TakeIsbn>| async move { Json(free(&take.number.unwrap())) });
        let numbers = Router::new()
            .route("/api/v1/organizations/{id}/isbns", list.post(add))
            .route(
                "/api/v1/organizations/{id}/isbns/{digits}",
                put(mark).delete(remove),
            )
            .route(
                "/api/v1/organizations/{id}/isbns/{digits}/free",
                post(remove),
            )
            .route("/api/v1/projects/{id}/isbns", own);
        let api = Api::new(&serve(numbers).await).unwrap();
        let digits = "9783161484100";

        let list = api.isbns("pws_ann", PRESS, (true, "a & b"), 200).await;
        let added = api.add_isbns("pws_ann", PRESS, "978-3-16-14841").await;
        let atlas = IsbnMark {
            title: "Atlas".to_owned(),
            form: IsbnForm::Print,
        };
        let marked = api.mark_isbn("pws_ann", PRESS, digits, &atlas).await;
        api.free_isbn("pws_ann", PRESS, digits).await.unwrap();
        api.remove_isbn("pws_ann", PRESS, digits).await.unwrap();
        let own = api.project_isbns("pws_ann", PRESS).await;
        let request = TakeIsbn {
            form: IsbnForm::Ebook,
            current: None,
            number: Some(digits.to_owned()),
        };
        let taken = api.take_isbn("pws_ann", PRESS, &request).await;

        assert_eq!(list.unwrap().taken, 1);
        assert_eq!(added.unwrap().added, 10);
        assert_eq!(marked.unwrap(), free(digits));
        assert_eq!(own.unwrap(), ProjectIsbns::default());
        assert_eq!(taken.unwrap(), free(digits));
    }

    #[tokio::test]
    async fn the_corrections_of_recognized_text_go_to_the_server_and_come_back() {
        let made = TextFix {
            page: 2,
            start: 10,
            was: "rnelted".to_owned(),
            words: "melted".to_owned(),
            author_id: None,
            author_name: "Ann Lee".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
        };
        let listed = vec![made.clone()];
        let library = Router::new().route(
            "/api/v1/editions/{id}/text-fixes",
            get(|| async { Json(listed) }).post(|Json(new): Json<NewTextFix>| async move {
                assert_eq!((new.page, new.words.as_deref()), (2, Some("melted")));
                StatusCode::NO_CONTENT
            }),
        );
        let api = Api::new(&serve(library).await).unwrap();
        let new = NewTextFix {
            page: 2,
            start: 10,
            was: "rnelted".to_owned(),
            words: Some("melted".to_owned()),
        };

        api.fix_text("pws_ann", PRESS, &new).await.unwrap();

        assert_eq!(api.text_fixes("pws_ann", PRESS).await.unwrap(), [made]);
    }

    #[tokio::test]
    async fn the_quotations_go_to_the_server_and_come_back_with_their_pages() {
        let library = Router::new().route(
            "/api/v1/organizations/{id}/library/quotations",
            post(|Json(asked): Json<Vec<Quotation>>| async move {
                let checks: Vec<QuotationCheck> = asked
                    .iter()
                    .map(|quotation| QuotationCheck {
                        state: presswork_api::QuotationState::OtherPage,
                        edition_id: Some(PRESS),
                        page: Some(14),
                        label: Some("xiv".to_owned()),
                        text: Some(quotation.text.clone()),
                    })
                    .collect();
                Json(checks)
            }),
        );
        let api = Api::new(&serve(library).await).unwrap();
        let quotation = Quotation {
            key: "field-notes".to_owned(),
            citation: Some("p. 12".to_owned()),
            text: "Good paper".to_owned(),
        };

        let checks = api
            .check_quotations("pws_ann", PRESS, &[quotation])
            .await
            .unwrap();

        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0].label.as_deref(), Some("xiv"));
        assert_eq!(checks[0].text.as_deref(), Some("Good paper"));
    }

    #[tokio::test]
    async fn the_house_style_of_an_organization_comes_and_changes() {
        let styles = Router::new().route(
            "/api/v1/organizations/{id}/house-style",
            get(|Path(id): Path<Uuid>| async move {
                assert_eq!(id, PRESS);
                Json(HouseStyleText {
                    text: "[[rule]]\ntext = \"colour\"\n".to_owned(),
                    updated_at: None,
                    updated_by_name: Some("Ann".to_owned()),
                })
            })
            .put(|Json(change): Json<HouseStyleChange>| async move {
                Json(HouseStyleText {
                    text: change.text,
                    updated_at: None,
                    updated_by_name: Some("Ann".to_owned()),
                })
            }),
        );
        let api = Api::new(&serve(styles).await).unwrap();

        let style = api.house_style("pws_ann", PRESS).await.unwrap();
        let changed = api
            .set_house_style("pws_ann", PRESS, "[[rule]]\ntext = \"b\"\n")
            .await
            .unwrap();

        assert_eq!(style.text, "[[rule]]\ntext = \"colour\"\n");
        assert_eq!(changed.text, "[[rule]]\ntext = \"b\"\n");
        assert_eq!(changed.updated_by_name.as_deref(), Some("Ann"));
    }

    #[tokio::test]
    async fn a_new_project_gets_its_name() {
        let api = Api::new(&serve(press()).await).unwrap();

        let project = api.create_project("pws_ann", PRESS, "Atlas").await.unwrap();

        assert_eq!(project.name, "Atlas");
        assert_eq!(project.organization_id, PRESS);
        assert!(api.create_project("pws_bob", PRESS, "Atlas").await.is_err());
    }

    fn image(path: &str) -> ProjectFile {
        ProjectFile {
            id: NOTES,
            project_id: NOTES,
            path: path.to_owned(),
            size: 3,
            sha256: "00".repeat(32),
        }
    }

    #[tokio::test]
    async fn the_files_of_a_project_go_to_the_server_and_come_back() {
        let files = Router::new()
            .route(
                "/api/v1/projects/{id}/files",
                get(|| async { Json(vec![image("map.png")]) }).put(
                    |Query(query): Query<HashMap<String, String>>, content: Bytes| async move {
                        assert_eq!(content.as_ref(), b"png");
                        Json(image(&query["path"]))
                    },
                ),
            )
            .route(
                "/api/v1/project-files/{id}",
                get(|| async { "png" })
                    .patch(
                        |Json(change): Json<PathChange>| async move { Json(image(&change.path)) },
                    )
                    .delete(|| async { StatusCode::NO_CONTENT }),
            )
            .route(
                "/api/v1/documents/{id}",
                patch(|Json(change): Json<PathChange>| async move {
                    Json(Document {
                        path: change.path,
                        ..main_document()
                    })
                })
                .delete(|| async { StatusCode::NO_CONTENT }),
            );
        let api = Api::new(&serve(files).await).unwrap();
        let token = "pws_ann";

        let listed = api.project_files(token, NOTES).await.unwrap();
        let sent = api
            .put_project_file(token, NOTES, "images/a & b.png", b"png".to_vec())
            .await
            .unwrap();
        let content = api.project_file(token, NOTES).await.unwrap();
        let moved = api
            .rename_project_file(token, NOTES, "plan.png")
            .await
            .unwrap();
        let renamed = api.rename_document(token, NOTES, "one.typ").await.unwrap();

        assert_eq!(listed, [image("map.png")]);
        assert_eq!(sent.path, "images/a & b.png");
        assert_eq!(content, b"png");
        assert_eq!(moved.path, "plan.png");
        assert_eq!(renamed.path, "one.typ");
        assert!(api.delete_project_file(token, NOTES).await.is_ok());
        assert!(api.delete_document(token, NOTES).await.is_ok());
    }

    fn letterhead() -> TeamPackage {
        TeamPackage {
            id: NOTES,
            organization_id: PRESS,
            name: "letterhead".to_owned(),
            version: "1.0.0".to_owned(),
            description: None,
            authors: vec!["Ann".to_owned()],
            license: None,
            repository: None,
            compiler: None,
            size: 7,
            sha256: "00".to_owned(),
            published_by_name: Some("Ann".to_owned()),
            published_at: Timestamp::UNIX_EPOCH,
            is_archived: false,
        }
    }

    #[tokio::test]
    async fn projects_and_packages_go_to_the_archive_and_come_back() {
        let expected = |state| {
            put(move |Json(change): Json<ItemStateChange>| async move {
                assert_eq!(change.state, state);
                StatusCode::NO_CONTENT
            })
        };
        let items = RemovedItems::default();
        let server = Router::new()
            .route("/api/v1/projects/{id}/state", expected(ItemState::Archived))
            .route(
                "/api/v1/organizations/{id}/packages/letterhead/state",
                expected(ItemState::Deleted),
            )
            .route(
                "/api/v1/organizations/{id}/removed",
                get(|| async { Json(RemovedItems::default()) }),
            );
        let api = Api::new(&serve(server).await).unwrap();
        let token = "pws_ann";
        let deleted = ItemStateChange {
            state: ItemState::Deleted,
            versions: vec!["1.0.0".to_owned()],
        };

        api.set_project_state(token, NOTES, ItemState::Archived)
            .await
            .unwrap();
        api.set_package_state(token, PRESS, "letterhead", &deleted)
            .await
            .unwrap();

        assert_eq!(api.removed_items(token, PRESS).await.unwrap(), items);
    }

    #[tokio::test]
    async fn a_package_goes_to_the_organization_and_comes_back() {
        let packages = Router::new()
            .route(
                "/api/v1/organizations/{id}/packages",
                get(|| async { Json([letterhead()]) }).post(
                    |headers: HeaderMap, uri: axum::http::Uri, archive: Bytes| async move {
                        assert_eq!(uri.query(), Some(format!("draft={NOTES}").as_str()));
                        assert_eq!(headers["content-type"], "application/gzip");
                        assert_eq!(archive.as_ref(), b"archive");
                        Json(letterhead())
                    },
                ),
            )
            .route(
                "/api/v1/packages/{id}",
                get(|| async { "archive" }).delete(|| async { StatusCode::NO_CONTENT }),
            )
            .route(
                "/api/v1/packages/{id}/draft",
                post(|| async { Json(notes(PRESS, "letterhead")) }),
            );
        let api = Api::new(&serve(packages).await).unwrap();
        let token = "pws_ann";

        let draft = api.open_draft(token, NOTES).await.unwrap();
        let sent = api
            .publish_package(token, PRESS, b"archive".to_vec(), Some(draft.id))
            .await
            .unwrap();

        assert_eq!(sent, letterhead());
        assert_eq!(api.packages(token, PRESS).await.unwrap(), [sent]);
        assert_eq!(api.package_archive(token, NOTES).await.unwrap(), b"archive");
        assert!(api.delete_package(token, NOTES).await.is_ok());
    }

    #[tokio::test]
    async fn a_new_document_gets_its_path() {
        let api = Api::new(&serve(press()).await).unwrap();

        let document = api
            .create_document("pws_ann", NOTES, "chapters/one.typ")
            .await
            .unwrap();

        assert_eq!(document.project_id, NOTES);
        assert_eq!(document.path, "chapters/one.typ");
    }
}
