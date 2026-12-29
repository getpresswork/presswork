use std::sync::Arc;

use iced::advanced::widget::{Id, operate};
use iced::alignment::Vertical;
use iced::futures::channel::oneshot;
use iced::widget::{button, column, container, row, rule};
use iced::{Element, Fill, Task};
use jiff::tz::TimeZone;
use presswork_api::{NewProof, PROOF_DAYS, Proof, ProofComment};
use presswork_client::Api;
use presswork_i18n::dates;
use presswork_typst::{PagedDocument, ProofPage, proof_pages};
use presswork_ui::confirm::confirms;
use presswork_ui::reveal::reveal;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::small_button;
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, line_height, space as gap};
use uuid::Uuid;

use crate::admin_panel::{Choice, choose};
use crate::confirm::{self, Asked};
use crate::i18n::{FluentArgs, Localizer};
use crate::newest::Newest;
use crate::publish_view;
use crate::server_dialog::{Connection, Problem, problem, problem_text};

const DAYS: [i32; 4] = [7, 14, PROOF_DAYS, 90];

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 20] = [
    "proofs-title",
    "proofs-of-project",
    "proofs-note",
    "proofs-name",
    "proofs-open-for",
    "proofs-days",
    "proofs-make",
    "proofs-sending",
    "proofs-no-pages",
    "proofs-render-failed",
    "proofs-old-server",
    "proofs-link-ready",
    "proofs-copy",
    "proofs-empty",
    "proofs-open",
    "proofs-closed",
    "proofs-comments",
    "proofs-close",
    "proofs-close-confirm",
    "proofs-page",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<Vec<Proof>, Problem>),
    Title(String),
    Days(i32),
    Make,
    Made(Result<Link, Trouble>),
    Copy,
    Close(Uuid),
    KeepOpen,
    Closed(Result<(), Problem>),
    Open(Uuid),
    CommentsLoaded(Uuid, Result<Vec<ProofComment>, Problem>),
    Show(Uuid),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) proof: Uuid,
    pub(crate) address: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Trouble {
    NoPages,
    Render,
    OldServer,
    Server(Problem),
}

impl From<Problem> for Trouble {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::Status(404 | 405) => Self::OldServer,
            problem => Self::Server(problem),
        }
    }
}

#[derive(Debug)]
pub(crate) struct ProofsView {
    project: Uuid,
    name: String,
    title: String,
    days: i32,
    proofs: Option<Vec<Proof>>,
    loads: Newest,
    sending: bool,
    link: Option<Link>,
    open: Option<Uuid>,
    comments: Vec<ProofComment>,
    /// The proof and the page of a new comment, until the comment is in view.
    wanted: Option<(Uuid, i32)>,
    selected: Option<Uuid>,
    trouble: Option<Trouble>,
    asked: Asked,
    zone: TimeZone,
}

impl ProofsView {
    pub(crate) fn new(project: Uuid, name: String) -> Self {
        Self {
            project,
            title: name.clone(),
            name,
            days: PROOF_DAYS,
            proofs: None,
            loads: Newest::default(),
            sending: false,
            link: None,
            open: None,
            comments: Vec::new(),
            wanted: None,
            selected: None,
            trouble: None,
            asked: Asked::default(),
            zone: TimeZone::system(),
        }
    }

    pub(crate) fn project(&self) -> Uuid {
        self.project
    }

    pub(crate) fn comment(&self, id: Uuid) -> Option<&ProofComment> {
        self.comments.iter().find(|comment| comment.id == id)
    }

    /// Opens the comments of a proof, and brings the newest comment on a page into view.
    pub(crate) fn reveal(
        &mut self,
        proof: Uuid,
        page: i32,
        connection: &Connection,
    ) -> Task<Message> {
        self.open = None;
        self.wanted = Some((proof, page));
        Task::batch([self.load(connection), self.open(proof, connection)])
    }

    pub(crate) fn refresh(&mut self, proof: Uuid, connection: &Connection) -> Task<Message> {
        let comments = if self.open == Some(proof) {
            load_comments(proof, connection)
        } else {
            Task::none()
        };
        Task::batch([self.load(connection), comments])
    }

    fn show_wanted(&mut self) -> Task<Message> {
        let Some((proof, page)) = self.wanted else {
            return Task::none();
        };
        if self.open != Some(proof) || self.proofs.is_none() {
            return Task::none();
        }
        let newest = self
            .comments
            .iter()
            .filter(|comment| comment.page == page)
            .max_by_key(|comment| comment.created_at);
        let Some(comment) = newest else {
            return Task::none();
        };
        let row = row_id(comment.id);
        self.selected = Some(comment.id);
        self.wanted = None;
        operate(reveal(Id::new(publish_view::PAGE), row))
    }

    pub(crate) fn load(&mut self, connection: &Connection) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        let project = self.project;
        self.loads.only(Task::perform(
            async move { api.proofs(&token, project).await.map_err(problem) },
            Message::Loaded,
        ))
    }

    pub(crate) fn update(
        &mut self,
        message: Message,
        connection: &Connection,
        document: Option<Arc<PagedDocument>>,
    ) -> Task<Message> {
        match message {
            Message::Loaded(Ok(proofs)) => {
                self.proofs = Some(proofs);
                return self.show_wanted();
            }
            Message::Loaded(Err(problem)) | Message::Closed(Err(problem)) => {
                self.trouble = Some(problem.into());
            }
            Message::Title(title) => self.title = title,
            Message::Days(days) => self.days = days,
            Message::Make => return self.make(connection, document),
            Message::Made(result) => {
                self.sending = false;
                match result {
                    Ok(link) => self.link = Some(link),
                    Err(trouble) => self.trouble = Some(trouble),
                }
                return self.load(connection);
            }
            Message::Copy => {
                if let Some(link) = &self.link {
                    return iced::clipboard::write(link.address.clone());
                }
            }
            Message::Close(proof) => {
                if self.asked.confirms(proof) {
                    return self.close(proof, connection);
                }
            }
            Message::KeepOpen => self.asked.cancel(),
            Message::Closed(Ok(())) => return self.load(connection),
            Message::Open(proof) => return self.open(proof, connection),
            Message::CommentsLoaded(proof, result) => {
                if self.open == Some(proof) {
                    match result {
                        Ok(comments) => {
                            self.comments = comments;
                            return self.show_wanted();
                        }
                        Err(problem) => self.trouble = Some(problem.into()),
                    }
                }
            }
            Message::Show(comment) => self.selected = Some(comment),
        }
        Task::none()
    }

    fn make(
        &mut self,
        connection: &Connection,
        document: Option<Arc<PagedDocument>>,
    ) -> Task<Message> {
        let title = self.title.trim().to_owned();
        if self.sending || title.is_empty() {
            return Task::none();
        }
        self.trouble = None;
        self.link = None;
        let Some(document) = document else {
            self.trouble = Some(Trouble::NoPages);
            return Task::none();
        };
        self.sending = true;
        let Connection { api, token, .. } = connection.clone();
        let (project, days) = (self.project, self.days);
        Task::perform(
            async move {
                let pages = pages_of(document).await?;
                send(&api, &token, project, title, days, pages).await
            },
            Message::Made,
        )
    }

    fn close(&mut self, proof: Uuid, connection: &Connection) -> Task<Message> {
        self.trouble = None;
        self.link = self.link.take().filter(|link| link.proof != proof);
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.close_proof(&token, proof).await.map_err(problem) },
            Message::Closed,
        )
    }

    fn open(&mut self, proof: Uuid, connection: &Connection) -> Task<Message> {
        self.comments.clear();
        if self.open.take() == Some(proof) {
            return Task::none();
        }
        self.open = Some(proof);
        load_comments(proof, connection)
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        can_make: bool,
    ) -> Element<'a, Message> {
        let muted = |words: String| text(words).size(font_size::SMALL).style(style::muted);
        let of_project = (!can_make && !self.name.is_empty()).then(|| {
            let mut args = FluentArgs::new();
            args.set("name", self.name.clone());
            text(localizer.format("proofs-of-project", &args)).font(font::UI_SEMIBOLD)
        });
        let mut content = column![
            text(localizer.text("proofs-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::TITLE)
                .line_height(line_height::TITLE),
        ]
        .push(of_project)
        .push(muted(localizer.text("proofs-note")))
        .push(can_make.then(|| self.form(localizer)))
        .spacing(gap::M);
        if self.sending {
            content = content.push(muted(localizer.text("proofs-sending")));
        }
        if let Some(trouble) = &self.trouble {
            content = content.push(
                text(trouble_text(trouble, localizer))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        if let Some(link) = &self.link {
            content = content.push(Self::link_box(link, localizer));
        }
        content = match self.proofs.as_deref() {
            None if self.trouble.is_none() => content.push(skeleton(3).lines(2).view()),
            None => content,
            Some([]) => content.push(muted(localizer.text("proofs-empty"))),
            Some(proofs) => {
                let rows = proofs.iter().map(|proof| {
                    column![
                        rule::horizontal(1).style(style::hairline),
                        self.proof_row(proof, localizer, can_make),
                    ]
                    .spacing(gap::S)
                    .into()
                });
                content.push(column(rows).spacing(gap::S))
            }
        };
        content.width(Fill).into()
    }

    fn form<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let ready = !self.sending && !self.title.trim().is_empty();
        let choice = |days: i32| {
            let mut args = FluentArgs::new();
            args.set("count", days);
            Choice {
                value: days,
                name: localizer.format("proofs-days", &args),
            }
        };
        row![
            text_input(&localizer.text("proofs-name"), &self.title)
                .on_input(Message::Title)
                .on_submit(Message::Make)
                .padding([gap::XS + gap::XXS, gap::S])
                .style(style::field),
            text(localizer.text("proofs-open-for"))
                .size(font_size::SMALL)
                .style(style::muted),
            choose(
                DAYS.map(choice).to_vec(),
                Some(choice(self.days)),
                |choice| Message::Days(choice.value)
            ),
            button(text(localizer.text("proofs-make")))
                .padding([gap::XS + gap::XXS, gap::M])
                .style(style::primary)
                .on_press_maybe(ready.then_some(Message::Make)),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
    }

    fn link_box<'a>(link: &'a Link, localizer: &Localizer) -> Element<'a, Message> {
        container(
            column![
                text(localizer.text("proofs-link-ready")).size(font_size::SMALL),
                row![
                    text(link.address.as_str())
                        .font(font::MONO)
                        .size(font_size::SMALL)
                        .width(Fill),
                    confirms(
                        small_button(localizer.text("proofs-copy"), style::primary)
                            .on_press(Message::Copy)
                    )
                    .on_accent(),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            ]
            .spacing(gap::XS),
        )
        .padding(gap::M)
        .width(Fill)
        .style(style::frame)
        .into()
    }

    fn proof_row<'a>(
        &'a self,
        proof: &'a Proof,
        localizer: &Localizer,
        in_preview: bool,
    ) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("person", proof.created_by_name.clone());
        args.set("pages", proof.page_count);
        args.set(
            "date",
            dates::day_of(
                localizer,
                proof.expires_at,
                jiff::Timestamp::now(),
                &self.zone,
            ),
        );
        let state = if proof.open {
            "proofs-open"
        } else {
            "proofs-closed"
        };
        let mut count = FluentArgs::new();
        count.set("count", proof.comment_count);
        let comments = (proof.comment_count > 0).then(|| {
            text(localizer.format("proofs-comments", &count))
                .size(font_size::SMALL)
                .style(style::tone(Tone::Accent))
        });
        let opens = proof.comment_count > 0 && !self.asked.is(proof.id);
        let close: Option<Element<'_, Message>> = proof.open.then(|| {
            if self.asked.is(proof.id) {
                return confirm::question(
                    localizer,
                    localizer.text("proofs-close-confirm"),
                    Message::Close(proof.id),
                    Message::KeepOpen,
                );
            }
            small_button(localizer.text("proofs-close"), style::secondary)
                .on_press(Message::Close(proof.id))
                .into()
        });
        let heading = row![
            column![
                text(proof.title.as_str()).font(font::UI_SEMIBOLD),
                text(localizer.format(state, &args))
                    .size(font_size::SMALL)
                    .style(style::muted),
            ]
            .spacing(gap::XXS)
            .width(Fill),
        ]
        .push(comments)
        .push(close)
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let heading = button(heading).padding([gap::XS, gap::S]).width(Fill);
        let heading = if opens {
            heading
                .style(style::list_item(false))
                .on_press(Message::Open(proof.id))
        } else {
            heading.style(style::still_item(false))
        };
        if self.open != Some(proof.id) {
            return heading.into();
        }
        let list = self
            .comments
            .iter()
            .map(|comment| self.comment_row(comment, localizer, in_preview));
        column![heading, column(list).spacing(gap::XXS)]
            .spacing(gap::XS)
            .into()
    }

    fn comment_row<'a>(
        &self,
        comment: &'a ProofComment,
        localizer: &Localizer,
        in_preview: bool,
    ) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("page", comment.page);
        let time = dates::day_and_time(
            localizer,
            comment.created_at,
            jiff::Timestamp::now(),
            &self.zone,
        );
        let words = column![
            row![
                text(comment.author_name.as_str())
                    .font(font::UI_SEMIBOLD)
                    .size(font_size::SMALL),
                text(localizer.format("proofs-page", &args))
                    .size(font_size::SMALL)
                    .style(style::muted),
                text(time)
                    .size(font_size::CAPTION)
                    .line_height(line_height::CAPTION)
                    .style(style::muted),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center),
            text(comment.text.as_str()).size(font_size::SMALL),
        ]
        .spacing(gap::XXS);
        if !in_preview {
            return container(words)
                .padding([gap::XS, gap::S])
                .width(Fill)
                .id(row_id(comment.id))
                .into();
        }
        let row = button(words)
            .padding([gap::XS, gap::S])
            .width(Fill)
            .style(style::list_item(self.selected == Some(comment.id)))
            .on_press(Message::Show(comment.id));
        container(row).id(row_id(comment.id)).into()
    }
}

fn row_id(comment: Uuid) -> Id {
    Id::from(format!("proof-comment-{comment}"))
}

fn load_comments(proof: Uuid, connection: &Connection) -> Task<Message> {
    let Connection { api, token, .. } = connection.clone();
    Task::perform(
        async move { api.proof_comments(&token, proof).await.map_err(problem) },
        move |result| Message::CommentsLoaded(proof, result),
    )
}

fn trouble_text(trouble: &Trouble, localizer: &Localizer) -> String {
    match trouble {
        Trouble::NoPages => localizer.text("proofs-no-pages"),
        Trouble::Render => localizer.text("proofs-render-failed"),
        Trouble::OldServer => localizer.text("proofs-old-server"),
        Trouble::Server(problem) => problem_text(problem, localizer),
    }
}

async fn pages_of(document: Arc<PagedDocument>) -> Result<Vec<ProofPage>, Trouble> {
    let (sender, receiver) = oneshot::channel();
    let spawned = presswork_typst::thread("typst-proof").spawn(move || {
        let _ = sender.send(proof_pages(&document));
    });
    if let Err(error) = spawned {
        tracing::error!(%error, "The proof thread did not start");
    }
    match receiver.await {
        Ok(Ok(pages)) => Ok(pages),
        Ok(Err(error)) => {
            tracing::error!(%error, "The proof pages were not made");
            Err(Trouble::Render)
        }
        Err(_) => Err(Trouble::Render),
    }
}

async fn send(
    api: &Api,
    token: &str,
    project: Uuid,
    title: String,
    days: i32,
    pages: Vec<ProofPage>,
) -> Result<Link, Trouble> {
    let (texts, images): (Vec<String>, Vec<Vec<u8>>) = pages
        .into_iter()
        .map(|page| (page.text, page.image))
        .unzip();
    let new = NewProof {
        title,
        days,
        pages: texts,
    };
    let made = api
        .create_proof(token, project, &new)
        .await
        .map_err(problem)?;
    for (index, image) in images.into_iter().enumerate() {
        if let Err(error) = api
            .put_proof_page(token, made.proof.id, index + 1, image)
            .await
        {
            if let Err(error) = api.close_proof(token, made.proof.id).await {
                tracing::warn!(%error, "A proof without all its pages stays on the server");
            }
            return Err(problem(error).into());
        }
    }
    tracing::info!(proof = %made.proof.id, "Proof link made");
    Ok(Link {
        proof: made.proof.id,
        address: api.proof_link(&made.token),
    })
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use jiff::Timestamp;
    use presswork_api::CreatedProof;

    use super::*;
    use crate::testing::{Route, run_task, serve, waits};

    const PROJECT: Uuid = Uuid::from_u128(2);
    const PROOF: Uuid = Uuid::from_u128(70);
    const SENDING: &str = "Presswork sends the pages to the server.";

    fn connection_to(server: &str) -> Connection {
        Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn connection() -> Connection {
        connection_to("https://press.example.com")
    }

    fn proof(open: bool) -> Proof {
        Proof {
            id: PROOF,
            project_id: PROJECT,
            title: "First proof".to_owned(),
            created_by: None,
            created_by_name: "Ann".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
            expires_at: "2027-01-20T12:00:00Z".parse().unwrap(),
            open,
            page_count: 2,
            comment_count: 1,
        }
    }

    /// A higher number is a later comment.
    fn comment(id: u32, page: i32, words: &str) -> ProofComment {
        ProofComment {
            id: Uuid::from_u128(id.into()),
            page,
            x: None,
            y: None,
            author_name: "Cleo".to_owned(),
            text: words.to_owned(),
            created_at: Timestamp::from_second(id.into()).unwrap(),
        }
    }

    fn view() -> ProofsView {
        let mut view = ProofsView::new(PROJECT, "Field Notes".to_owned());
        view.zone = TimeZone::UTC;
        view
    }

    fn document() -> Arc<PagedDocument> {
        let compiler = crate::compiler::Compiler::new();
        let output = compiler.run_now("Paper #pagebreak() Ink").unwrap();
        let analysis = output.analysis.unwrap();
        Arc::clone(analysis.shared_document().unwrap())
    }

    fn shows(view: &ProofsView, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(view.view(&localizer, true)).find(words).is_ok()
    }

    fn made() -> Route {
        let made = CreatedProof {
            proof: proof(true),
            token: "pwp_abc".to_owned(),
        };
        Route::json(
            &format!("POST /api/v1/projects/{PROJECT}/proofs"),
            &serde_json::to_value(made).unwrap(),
        )
        .status(201)
    }

    fn page(number: i32, status: u16) -> Route {
        Route::new(&format!("PUT /api/v1/proofs/{PROOF}/pages/{number}"), "").status(status)
    }

    #[test]
    fn each_text_of_the_proofs_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_link_appears_after_all_pages_are_on_the_server() {
        let server = serve(vec![made(), page(1, 204), page(2, 204)]);
        let mut view = view();

        let task = view.update(Message::Make, &connection_to(&server), Some(document()));
        assert!(shows(&view, SENDING));
        for message in run_task(task) {
            let _ = view.update(message, &connection(), None);
        }

        let address = format!("{server}/proofs/pwp_abc");
        assert!(shows(&view, &address));
        assert!(!shows(&view, SENDING));
        for _ in 0..2 {
            let _ = view.update(Message::Close(PROOF), &connection(), None);
        }
        assert!(!shows(&view, &address));
    }

    #[test]
    fn a_page_that_does_not_go_up_gives_no_link() {
        let close = Route::new(&format!("DELETE /api/v1/proofs/{PROOF}"), "").status(204);
        let server = serve(vec![made(), page(1, 500), close]);
        let mut view = view();

        let task = view.update(Message::Make, &connection_to(&server), Some(document()));
        for message in run_task(task) {
            let _ = view.update(message, &connection(), None);
        }

        assert_eq!(view.link, None);
        assert_eq!(view.trouble, Some(Trouble::Server(Problem::Status(500))));
    }

    #[test]
    fn a_document_with_errors_gives_no_link() {
        let mut view = view();

        let _ = view.update(Message::Make, &connection(), None);

        assert!(!view.sending);
        assert!(shows(
            &view,
            "The document has errors. Correct the errors, then make the link again."
        ));
    }

    #[test]
    fn the_list_shows_the_state_and_the_comments_of_each_proof() {
        let mut view = view();
        assert!(waits(view.view(&Localizer::english(), true)));
        let _ = view.update(Message::Loaded(Ok(vec![proof(true)])), &connection(), None);
        let day = dates::day_of(
            &Localizer::english(),
            proof(true).expires_at,
            Timestamp::now(),
            &TimeZone::UTC,
        );
        assert!(shows(&view, &format!("Ann · 2 pages · Open until {day}")));

        let _ = view.update(Message::Open(PROOF), &connection(), None);
        let loaded = Message::CommentsLoaded(PROOF, Ok(vec![comment(71, 2, "A wide space.")]));
        let _ = view.update(loaded, &connection(), None);

        assert!(shows(&view, "Cleo"));
        assert!(shows(&view, "Page 2"));
        let localizer = Localizer::english();
        let mut ui = simulator(view.view(&localizer, true));
        ui.click("A wide space.").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::Show(id)] if *id == Uuid::from_u128(71)),
            "{messages:?}"
        );
    }

    #[test]
    fn a_new_comment_from_the_inbox_is_selected_when_the_proofs_and_the_comments_are_there() {
        let comments = || {
            let comments = [
                comment(71, 1, "Paper?"),
                comment(73, 2, "A new one."),
                comment(72, 2, "An old one."),
            ];
            Message::CommentsLoaded(PROOF, Ok(comments.into()))
        };
        let proofs = || Message::Loaded(Ok(vec![proof(true)]));
        for messages in [[proofs(), comments()], [comments(), proofs()]] {
            let mut view = view();
            let _ = view.reveal(PROOF, 2, &connection());
            assert_eq!(view.selected, None);

            for message in messages {
                let _ = view.update(message, &connection(), None);
            }

            assert_eq!(view.selected, Some(Uuid::from_u128(73)));
            assert_eq!(view.wanted, None);
        }
    }

    #[test]
    fn a_refresh_gets_the_new_comments_of_the_open_proof() {
        let server = serve(vec![
            Route::json(
                &format!("GET /api/v1/projects/{PROJECT}/proofs"),
                &serde_json::to_value(vec![proof(true)]).unwrap(),
            ),
            Route::json(
                &format!("GET /api/v1/proofs/{PROOF}/comments"),
                &serde_json::to_value(vec![comment(71, 2, "A wide space.")]).unwrap(),
            ),
        ]);
        let mut view = view();
        let _ = view.update(Message::Loaded(Ok(Vec::new())), &connection(), None);
        let _ = view.update(Message::Open(PROOF), &connection(), None);

        for message in run_task(view.refresh(PROOF, &connection_to(&server))) {
            let _ = view.update(message, &connection(), None);
        }

        assert!(shows(&view, "First proof"));
        assert!(shows(&view, "A wide space."));
    }

    #[test]
    fn a_click_on_the_title_of_a_proof_opens_its_comments() {
        let mut view = view();
        let _ = view.update(Message::Loaded(Ok(vec![proof(true)])), &connection(), None);
        let localizer = Localizer::english();

        let mut ui = simulator(view.view(&localizer, true));
        ui.click("First proof").unwrap();

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::Open(PROOF)]),
            "{messages:?}"
        );
    }

    #[test]
    fn close_in_the_row_of_a_proof_does_not_open_its_comments() {
        let mut view = view();
        let _ = view.update(Message::Loaded(Ok(vec![proof(true)])), &connection(), None);
        let localizer = Localizer::english();

        let mut ui = simulator(view.view(&localizer, true));
        ui.click("Close the link").unwrap();

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::Close(PROOF)]),
            "{messages:?}"
        );
    }

    #[test]
    fn proofs_of_a_different_project_show_its_name() {
        let localizer = Localizer::english();
        let name = "Project: Field Notes";
        let view = view();

        assert!(!shows(&view, name));
        assert!(simulator(view.view(&localizer, false)).find(name).is_ok());
    }

    #[test]
    fn a_link_closes_only_after_a_second_click() {
        let mut view = view();
        let _ = view.update(Message::Loaded(Ok(vec![proof(true)])), &connection(), None);

        let task = view.update(Message::Close(PROOF), &connection(), None);
        assert_eq!(task.units(), 0);
        assert!(shows(&view, "Close the link and delete its pages"));

        let _ = view.update(Message::KeepOpen, &connection(), None);
        assert!(shows(&view, "Close the link"));
    }

    #[test]
    fn a_closed_proof_has_no_close_button() {
        let mut view = view();
        let _ = view.update(Message::Loaded(Ok(vec![proof(false)])), &connection(), None);

        assert!(shows(&view, "Ann · 2 pages · Closed"));
        assert!(!shows(&view, "Close the link"));
    }

    #[test]
    fn an_older_server_asks_for_an_update() {
        let server = serve(Vec::new());
        let mut view = view();

        for message in run_task(view.load(&connection_to(&server))) {
            let _ = view.update(message, &connection(), None);
        }

        assert!(shows(
            &view,
            "This server cannot make proof links. Update the server to the newest version."
        ));
    }
}
