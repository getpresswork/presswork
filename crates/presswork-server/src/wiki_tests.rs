//! Tests of the wiki of an organization (D526).

use axum::http::StatusCode;
use jiff::{Timestamp, ToSpan as _};
use presswork_api::live::{ClientMessage, ServerMessage};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::backup::{backup, restore};
use crate::chat;
use crate::links::create_organization;
use crate::role_tests::{Person, Press, Wire, administer, code, id, running};
use crate::routes::tests::{app, send};
use crate::testing::test_database;
use crate::wiki;

impl Press {
    fn wiki(&self) -> String {
        format!("/organizations/{}/wiki", self.organization)
    }

    async fn page(&self, person: &Person, title: &str, parent: Option<&str>) -> String {
        let new = json!({ "title": title, "parent": parent });
        id(&self.done(person, "POST", &self.wiki(), Some(new)).await)
    }

    async fn change(&self, page: &str, change: Value) -> StatusCode {
        let path = format!("/wiki-pages/{page}");
        self.status(&self.cat, "PATCH", &path, Some(change)).await
    }

    async fn set(&self, person: &Person, page: &str, state: &str) -> StatusCode {
        let path = format!("/wiki-pages/{page}/state");
        let change = Some(json!({ "state": state }));
        self.status(person, "PUT", &path, change).await
    }

    /// The title of each page with the title of the page above it.
    async fn tree(&self) -> Vec<(String, String)> {
        let pages = self.done(&self.cat, "GET", &self.wiki(), None).await;
        let pages = pages.as_array().unwrap();
        let title = |page: &Value| page["title"].as_str().unwrap().to_owned();
        pages
            .iter()
            .map(|page| {
                let above = pages.iter().find(|above| above["id"] == page["parent"]);
                (title(page), above.map_or_else(String::new, title))
            })
            .collect()
    }

    async fn removed_pages(&self, person: &Person) -> Vec<String> {
        let path = format!("/organizations/{}/removed", self.organization);
        let items = self.done(person, "GET", &path, None).await;
        let pages = items["pages"].as_array().cloned().unwrap_or_default();
        let titles = pages.iter().map(|page| page["title"].as_str().unwrap());
        titles.map(str::to_owned).collect()
    }
}

fn tree(pages: &[(&str, &str)]) -> Vec<(String, String)> {
    pages
        .iter()
        .map(|(title, above)| ((*title).to_owned(), (*above).to_owned()))
        .collect()
}

#[tokio::test]
async fn the_pages_of_the_wiki_are_a_tree() {
    let Some(press) = Press::new().await else {
        return;
    };
    let style = press.page(&press.cat, "House style", None).await;
    press.page(&press.ann, " Commas ", Some(&style)).await;
    press.page(&press.cat, "authors", None).await;

    let pages = press.done(&press.cat, "GET", &press.wiki(), None).await;

    assert_eq!(
        press.tree().await,
        tree(&[
            ("authors", ""),
            ("Commas", "House style"),
            ("House style", "")
        ])
    );
    assert_eq!(pages[1]["created_by"], json!(press.ann.id));
    assert_eq!(pages[1]["changed_by_name"], "Ann");
}

#[tokio::test]
async fn a_page_gets_a_new_title_and_a_new_place() {
    let Some(press) = Press::new().await else {
        return;
    };
    let style = press.page(&press.cat, "House style", None).await;
    let commas = press.page(&press.ann, "Commas", None).await;

    let renamed = press.change(&commas, json!({ "title": "Commas 2" })).await;
    let moved = press.change(&commas, json!({ "parent": style })).await;
    let below = press.tree().await;
    let back = press.change(&commas, json!({ "parent": null })).await;

    assert_eq!([renamed, moved, back], [StatusCode::OK; 3]);
    assert_eq!(
        below,
        tree(&[("Commas 2", "House style"), ("House style", "")])
    );
    assert_eq!(
        press.tree().await,
        tree(&[("Commas 2", ""), ("House style", "")])
    );
}

#[tokio::test]
async fn a_page_cannot_go_below_itself_or_into_a_different_wiki() {
    let Some(press) = Press::new().await else {
        return;
    };
    let pool = &press.database.pool;
    let style = press.page(&press.cat, "House style", None).await;
    let commas = press.page(&press.cat, "Commas", Some(&style)).await;
    let lists = press.page(&press.cat, "Lists", Some(&commas)).await;
    press.set(&press.cat, &commas, "deleted").await;
    let guild = create_organization(pool, "Binders Guild").await.unwrap().id;
    let foreign = Uuid::now_v7();
    sqlx::query("INSERT INTO documents (id, organization_id) VALUES ($1, $2)")
        .bind(foreign)
        .bind(guild)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO wiki_pages (id, title, number) VALUES ($1, 'Glue', 1)")
        .bind(foreign)
        .execute(pool)
        .await
        .unwrap();

    for parent in [
        style.clone(),
        lists,
        commas,
        foreign.to_string(),
        Uuid::nil().to_string(),
    ] {
        let status = press.change(&style, json!({ "parent": parent })).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{parent}");
    }
    let new = Some(json!({ "title": "Glue", "parent": foreign }));
    let status = press.status(&press.cat, "POST", &press.wiki(), new).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_restored_page_has_its_pages_below_it_again() {
    let Some(press) = Press::new().await else {
        return;
    };
    let style = press.page(&press.cat, "House style", None).await;
    let commas = press.page(&press.cat, "Commas", Some(&style)).await;
    press.page(&press.cat, "Lists", Some(&commas)).await;
    let before = press.tree().await;

    let deleted = press.set(&press.cat, &commas, "deleted").await;
    let without = press.tree().await;
    let restored = press.set(&press.cat, &commas, "active").await;

    assert_eq!([deleted, restored], [StatusCode::NO_CONTENT; 2]);
    assert_eq!(
        without,
        tree(&[("House style", ""), ("Lists", "House style")])
    );
    assert_eq!(press.tree().await, before);
}

#[tokio::test]
async fn only_an_administrator_or_the_maker_deletes_and_restores_a_page() {
    let Some(press) = Press::new().await else {
        return;
    };
    let by_ann = press.page(&press.ann, "Printers", None).await;
    let by_cat = press.page(&press.cat, "House style", None).await;

    let foreign = press.set(&press.cat, &by_ann, "deleted").await;
    let archived = press.set(&press.cat, &by_cat, "archived").await;
    let own = press.set(&press.cat, &by_cat, "deleted").await;
    let administrator = press.set(&press.ann, &by_ann, "deleted").await;
    let restored = press.set(&press.cat, &by_ann, "active").await;

    assert_eq!(foreign, StatusCode::FORBIDDEN);
    assert_eq!(archived, StatusCode::BAD_REQUEST);
    assert_eq!([own, administrator], [StatusCode::NO_CONTENT; 2]);
    assert_eq!(restored, StatusCode::FORBIDDEN);
    assert_eq!(
        press.removed_pages(&press.ann).await,
        ["Printers", "House style"]
    );
    assert_eq!(press.removed_pages(&press.cat).await, ["House style"]);
    assert_eq!(press.removed_pages(&press.bob).await, [""; 0]);
}

#[tokio::test]
async fn a_page_goes_away_for_good_one_year_after_its_delete() {
    let Some(press) = Press::new().await else {
        return;
    };
    let pool = &press.database.pool;
    let style = press.page(&press.cat, "House style", None).await;
    let commas = press.page(&press.cat, "Commas", Some(&style)).await;
    let lists = press.page(&press.cat, "Lists", Some(&commas)).await;
    press.page(&press.cat, "Numbers", Some(&lists)).await;
    for page in [&commas, &lists] {
        press.set(&press.cat, page, "deleted").await;
    }
    let days = |days: i64| Timestamp::now() + (days * 24).hours();

    let early = wiki::purge(pool, days(364)).await.unwrap();
    let late = wiki::purge(pool, days(367)).await.unwrap();

    assert_eq!((early, late), (0, 2));
    assert_eq!(
        press.tree().await,
        tree(&[("House style", ""), ("Numbers", "House style")])
    );
    assert_eq!(press.removed_pages(&press.ann).await, [""; 0]);
}

#[tokio::test]
async fn each_route_answers_for_a_page_as_for_a_missing_one_without_the_right() {
    let Some(press) = Press::new().await else {
        return;
    };
    let page = press.page(&press.ann, "Atlas: the plan", None).await;
    let wiki = press.wiki();
    let (_, description) = send(
        app(&press.database.pool),
        "GET",
        "/api/v1/openapi.json",
        None,
        None,
    )
    .await;
    let mut tried = 0;

    for (pattern, methods) in description["paths"].as_object().unwrap() {
        let is_about_a_page = ["/api/v1/wiki-pages/", "/api/v1/documents/"]
            .iter()
            .any(|start| pattern.starts_with(start));
        if !is_about_a_page {
            continue;
        }
        let path = pattern.replace("{id}", &page).replace("{sequence}", "1");
        for method in methods.as_object().unwrap().keys() {
            let body = match (method.as_str(), pattern.as_str()) {
                ("patch", "/api/v1/documents/{id}") => Some(json!({ "path": "b.typ" })),
                ("patch", _) => Some(json!({ "title": "Mine" })),
                ("put", _) => Some(json!({ "state": "deleted" })),
                ("post", _) => Some(json!({
                    "anchor": { "start": [1], "end": [2], "quote": "paper" }, "text": "Which?"
                })),
                _ => None,
            };
            let path = path.replacen("/api/v1", "", 1);
            let status = press
                .status(&press.bob, &method.to_uppercase(), &path, body)
                .await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{method} {pattern}");
            tried += 1;
        }
    }

    assert!(tried >= 7, "only {tried} requests are about a page");
    let new = Some(json!({ "title": "Mine" }));
    for (method, body) in [("GET", None), ("POST", new)] {
        let status = press.status(&press.bob, method, &wiki, body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method}");
    }
}

/// The text of a page is a document. But the functions for the files of a project are not for it.
#[tokio::test]
async fn a_page_is_not_a_file_of_a_project() {
    let Some(press) = Press::new().await else {
        return;
    };
    let page = press.page(&press.ann, "House style", None).await;
    let document = format!("/documents/{page}");
    let ticket = json!({
        "anchor": { "start": [1], "end": [2], "quote": "paper" }, "text": "Which?"
    });

    for (method, path, body) in [
        (
            "PATCH",
            document.clone(),
            Some(json!({ "path": "main.typ" })),
        ),
        ("DELETE", document.clone(), None),
        ("GET", format!("{document}/tickets"), None),
        ("POST", format!("{document}/tickets"), Some(ticket)),
    ] {
        let status = press.status(&press.ann, method, &path, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
    }
}

#[tokio::test]
async fn two_persons_write_a_page_at_the_same_time() {
    let Some(press) = Press::new().await else {
        return;
    };
    // A reviewer does not change the text of a book, but writes the wiki.
    let reviewer = press.role("Reviewer").await;
    press.give(&press.cat, &reviewer).await;
    let page = press.page(&press.ann, "House style", None).await;
    let (server, _) = running(&press).await;
    let mut ann = Wire::open(&server, &press.ann, &page).await;
    let mut cat = Wire::open(&server, &press.cat, &page).await;

    assert!(matches!(
        cat.write("serial ").await,
        ServerMessage::Ack { .. }
    ));
    let ServerMessage::Updates { data, .. } = ann.next().await else {
        panic!("the change did not come");
    };
    ann.text.import(&data).unwrap();

    assert_eq!(ann.text.text(), "serial ");
    let edits = format!("/documents/{page}/edits");
    let steps = press.done(&press.ann, "GET", &edits, None).await;
    assert_eq!(steps[0]["author_name"], "Cat");
    let text = format!("{edits}/{}", steps[0]["last"]);
    let text = press.done(&press.ann, "GET", &text, None).await;
    assert_eq!(text["text"], "serial ");
    let pages = press.done(&press.ann, "GET", &press.wiki(), None).await;
    assert_eq!(pages[0]["changed_by_name"], "Cat");
}

#[tokio::test]
async fn a_person_who_does_not_see_all_projects_gets_no_text_of_the_wiki() {
    let Some(press) = Press::new().await else {
        return;
    };
    let page = press.page(&press.ann, "House style", None).await;
    let atlas = press.project("Atlas").await;
    let document = press.document(&atlas).await;
    let (server, router) = running(&press).await;
    let mut cat = Wire::open(&server, &press.cat, &page).await;
    assert!(matches!(cat.write("one ").await, ServerMessage::Ack { .. }));

    let editor = format!("/roles/{}", press.role("Editor").await);
    let off = json!({ "refuse": ["see_all_projects"] });
    administer(&press, &router, "PATCH", &editor, off).await;

    assert!(matches!(
        cat.next().await,
        ServerMessage::AccessChanged { .. }
    ));
    assert_eq!(code(&cat.write("two ").await), "invalid_request");
    for document in [&page, &document] {
        cat.say(&ClientMessage::Subscribe {
            document: document.parse().unwrap(),
            version: Vec::new(),
        })
        .await;
        assert_eq!(code(&cat.next().await), "not_found");
    }
}

#[tokio::test]
async fn a_change_of_the_tree_is_reported_only_to_those_who_see_the_wiki() {
    let Some(press) = Press::new().await else {
        return;
    };
    let notes = press.project("Field Notes").await;
    let document = press.document(&notes).await;
    let assignment = format!("/projects/{notes}/members/{}", press.bob.id);
    press.done(&press.ann, "PUT", &assignment, None).await;
    let (server, router) = running(&press).await;
    let mut bob = Wire::open(&server, &press.bob, &document).await;
    let mut cat = Wire::open(&server, &press.cat, &document).await;

    let new = json!({ "title": "House style" });
    administer(&press, &router, "POST", &press.wiki(), new).await;

    let told = ServerMessage::WikiChanged {
        organization: press.organization,
    };
    assert_eq!(cat.next().await, told);
    // The next message is the answer to the own change, so the change of the wiki did not come.
    assert!(matches!(bob.write("one ").await, ServerMessage::Ack { .. }));
}

impl Press {
    fn number_path(&self, number: i64) -> String {
        format!("/organizations/{}/numbers/{number}", self.organization)
    }

    async fn number(&self, person: &Person, number: i64) -> Value {
        let path = format!("{}?pages=true", self.number_path(number));
        self.done(person, "GET", &path, None).await
    }

    /// The places that name the number: the kind, the name, and the line.
    async fn mentions(&self, person: &Person, number: i64) -> Vec<String> {
        let reference = self.number(person, number).await;
        let mentions = reference["mentions"].as_array().cloned();
        let text = |mention: &Value| {
            let (kind, place) = mention["place"].as_object().unwrap().iter().next().unwrap();
            let name = ["title", "quote", "channel_name"]
                .iter()
                .find_map(|field| place[field].as_str());
            let excerpt = mention["excerpt"].as_str().unwrap();
            format!("{kind} {}: {excerpt}", name.unwrap())
        };
        mentions.unwrap_or_default().iter().map(text).collect()
    }

    /// Writes the words at the start of a page.
    async fn write(&self, page: &str, words: &str) {
        let (server, _) = running(self).await;
        let mut wire = Wire::open(&server, &self.cat, page).await;
        let answer = wire.write(words).await;
        assert!(matches!(answer, ServerMessage::Ack { .. }), "{answer:?}");
    }

    /// A public channel, or a private one of the person.
    async fn channel(&self, person: &Person, name: &str, private: bool) -> String {
        let path = format!("/organizations/{}/channels", self.organization);
        let new = json!({ "name": name, "private": private });
        id(&self.done(person, "POST", &path, Some(new)).await)
    }

    async fn say(&self, person: &Person, channel: &str, words: &str) {
        let channel = channel.parse().unwrap();
        chat::post(&self.database.pool, channel, person.id, words, None)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn pages_and_tasks_have_one_sequence_of_numbers() {
    let Some(press) = Press::new().await else {
        return;
    };
    let notes = press.project("Field Notes").await;
    let tasks = format!("/projects/{notes}/tasks");
    let style = press.page(&press.cat, "House style", None).await;
    let task = json!({ "title": "Proof the cover" });
    let task = press.done(&press.cat, "POST", &tasks, Some(task)).await;
    press.page(&press.cat, "Printers", None).await;

    let pages = press.done(&press.cat, "GET", &press.wiki(), None).await;

    assert_eq!(task["number"], 2);
    assert_eq!([&pages[0]["number"], &pages[1]["number"]], [1, 3]);
    press
        .change(&style, json!({ "title": "House rules" }))
        .await;
    let found = press.number(&press.cat, 1).await;
    assert_eq!(
        found["target"]["page"],
        json!({ "page": style, "title": "House rules" })
    );
}

#[tokio::test]
async fn a_page_names_each_place_that_mentions_it() {
    let Some(press) = Press::new().await else {
        return;
    };
    let notes = press.project("Field Notes").await;
    let style = press.page(&press.ann, "House style", None).await;
    let paper = press.page(&press.ann, "Paper", None).await;
    press.write(&paper, "= Paper\nAsk #1 and #2.\n").await;
    press.write(&style, "Not #1 itself.").await;
    let task = json!({ "title": "Proof the cover", "description": "As in #1." });
    let tasks = format!("/projects/{notes}/tasks");
    let task = press.done(&press.ann, "POST", &tasks, Some(task)).await;
    let other = json!({ "title": "Order the paper" });
    let other = press.done(&press.ann, "POST", &tasks, Some(other)).await;
    let comments = format!("/tasks/{}/comments", id(&other));
    let comment = Some(json!({ "text": "See #1, please." }));
    press.done(&press.ann, "POST", &comments, comment).await;
    let tickets = format!("/documents/{}/tickets", press.document(&notes).await);
    let ticket = json!({
        "anchor": { "start": [1], "end": [2], "quote": "fine paper" }, "text": "Is it #1?"
    });
    press.done(&press.ann, "POST", &tickets, Some(ticket)).await;
    let covers = press.channel(&press.ann, "covers", false).await;
    press
        .say(&press.ann, &covers, "Read #1 first.\nThen #12.")
        .await;

    let found = press.mentions(&press.cat, 1).await;

    assert_eq!(
        found,
        [
            "page Paper: Ask #1 and #2.",
            "task Order the paper: See #1, please.",
            "task Proof the cover: As in #1.",
            "ticket fine paper: Is it #1?",
            "message covers: Read #1 first.",
        ]
    );
    let change = Some(json!({ "description": "As before." }));
    let path = format!("/tasks/{}", id(&task));
    press.done(&press.ann, "PATCH", &path, change).await;
    assert!(
        !press
            .mentions(&press.cat, 1)
            .await
            .contains(&"task Proof the cover: As in #1.".to_owned())
    );
}

#[tokio::test]
async fn a_task_names_the_pages_that_mention_it() {
    let Some(press) = Press::new().await else {
        return;
    };
    let notes = press.project("Field Notes").await;
    let task = Some(json!({ "title": "Proof the cover" }));
    let tasks = format!("/projects/{notes}/tasks");
    press.done(&press.ann, "POST", &tasks, task).await;
    let paper = press.page(&press.ann, "Paper", None).await;
    press.write(&paper, "Needed for #1.").await;
    let assignment = format!("/projects/{notes}/members/{}", press.bob.id);
    press.done(&press.ann, "PUT", &assignment, None).await;

    assert_eq!(
        press.mentions(&press.cat, 1).await,
        ["page Paper: Needed for #1."]
    );
    // Bob sees the task, but not the wiki.
    assert_eq!(press.mentions(&press.bob, 1).await, Vec::<String>::new());
    press.set(&press.ann, &paper, "deleted").await;
    assert_eq!(press.mentions(&press.cat, 1).await, Vec::<String>::new());
}

#[tokio::test]
async fn a_mention_does_not_show_a_place_that_the_reader_must_not_see() {
    let Some(press) = Press::new().await else {
        return;
    };
    press.page(&press.ann, "House style", None).await;
    let secret = press.channel(&press.cat, "prices", true).await;
    press.say(&press.cat, &secret, "As in #1.").await;
    let old = press.project("Atlas").await;
    let task = Some(json!({ "title": "Proof the maps", "description": "See #1." }));
    let tasks = format!("/projects/{old}/tasks");
    press.done(&press.ann, "POST", &tasks, task).await;
    let state = format!("/projects/{old}/state");
    let deleted = Some(json!({ "state": "deleted" }));
    press.done(&press.ann, "PUT", &state, deleted).await;

    assert_eq!(press.mentions(&press.ann, 1).await, Vec::<String>::new());
    assert_eq!(
        press.mentions(&press.cat, 1).await,
        ["message prices: As in #1."]
    );
}

#[tokio::test]
async fn the_number_of_a_page_is_not_there_for_others_and_for_older_clients() {
    let Some(press) = Press::new().await else {
        return;
    };
    let style = press.page(&press.ann, "House style", None).await;
    let path = press.number_path(1);
    let with_pages = format!("{path}?pages=true");

    for (person, path) in [(&press.cat, &path), (&press.bob, &with_pages)] {
        let status = press.status(person, "GET", path, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    let status = press.status(&press.cat, "GET", &with_pages, None).await;
    assert_eq!(status, StatusCode::OK);
    press.set(&press.ann, &style, "deleted").await;
    let status = press.status(&press.cat, "GET", &with_pages, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_search_finds_the_pages_with_all_the_words() {
    let Some(press) = Press::new().await else {
        return;
    };
    let style = press.page(&press.ann, "House style", None).await;
    let paper = press.page(&press.ann, "Paper", None).await;
    let old = press.page(&press.ann, "Old paper", None).await;
    press.write(&style, "Write “café” with an accent.\n").await;
    press
        .write(&paper, "= Paper\nThe café has 100% cotton paper.")
        .await;
    press.write(&old, "Cotton from the café.").await;
    press.set(&press.ann, &old, "deleted").await;
    let search = |words: &str| format!("{}/search?q={words}", press.wiki());
    let found = async |words: &str| {
        let found = press.done(&press.cat, "GET", &search(words), None).await;
        let found = found.as_array().unwrap().iter();
        found
            .map(|found| {
                (
                    found["page"].as_str().unwrap().to_owned(),
                    found["excerpt"].as_str().unwrap().to_owned(),
                )
            })
            .collect::<Vec<_>>()
    };

    let cotton = (paper.clone(), "The café has 100% cotton paper.".to_owned());
    assert_eq!(found("CAFE%20cotton").await, std::slice::from_ref(&cotton));
    let accent = (style.clone(), "Write “café” with an accent.".to_owned());
    assert_eq!(found("caf%C3%A9").await, [accent, cotton]);
    assert_eq!(found("100%25%20paper").await.len(), 1);
    assert_eq!(found("%25%25").await, []);
    assert_eq!(found("%20").await, []);
    press.write(&style, "Cotton too. ").await;
    assert_eq!(found("cotton").await.len(), 2);
    let path = search("cotton");
    let status = press.status(&press.bob, "GET", &path, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_activity_list_has_the_deleted_and_the_restored_pages() {
    let Some(press) = Press::new().await else {
        return;
    };
    let style = press.page(&press.cat, "House style", None).await;
    for state in ["deleted", "deleted", "active"] {
        press.set(&press.cat, &style, state).await;
    }
    let audit = format!("/organizations/{}/audit", press.organization);

    let with_wiki = format!("{audit}?wiki=true");
    let events = press.done(&press.ann, "GET", &with_wiki, None).await;
    let older = press.names(&press.ann, &audit, "action").await;

    let event = |index: usize| {
        ["action", "subject", "actor_name"].map(|field| events[index][field].as_str().unwrap())
    };
    assert_eq!(event(0), ["wiki_page_restored", "House style", "Cat"]);
    assert_eq!(event(1), ["wiki_page_deleted", "House style", "Cat"]);
    assert!(!older.iter().any(|action| action.starts_with("wiki")));
}

#[tokio::test]
async fn a_backup_keeps_the_wiki() {
    let Some(press) = Press::new().await else {
        return;
    };
    let Some(target) = test_database().await else {
        return;
    };
    let style = press.page(&press.ann, "House style", None).await;
    let paper = press.page(&press.ann, "Paper", Some(&style)).await;
    let old = press.page(&press.ann, "Old rules", None).await;
    press.write(&paper, "Cotton, as in #1.").await;
    press.set(&press.ann, &old, "deleted").await;
    // The search and the mentions read the text again, also after the restore.
    press.mentions(&press.cat, 1).await;
    let before = press.done(&press.cat, "GET", &press.wiki(), None).await;
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("presswork.tar.gz");

    let data = folder.path().join("data");
    backup(&press.database.pool, &data, &file).await.unwrap();
    let restored = folder.path().join("restored");
    restore(&target.pool, &restored, &file).await.unwrap();

    let press = Press {
        database: target,
        ..press
    };
    let after = press.done(&press.cat, "GET", &press.wiki(), None).await;
    assert_eq!(after, before);
    assert_eq!(
        press.mentions(&press.cat, 1).await,
        ["page Paper: Cotton, as in #1."]
    );
    let found = format!("{}/search?q=cotton", press.wiki());
    let found = press.done(&press.cat, "GET", &found, None).await;
    assert_eq!(found[0]["page"], json!(paper));
    assert_eq!(press.removed_pages(&press.ann).await, ["Old rules"]);
    let status = press.set(&press.ann, &old, "active").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    press.page(&press.ann, "New rules", None).await;
    let titles: Vec<String> = press.tree().await.into_iter().map(|page| page.0).collect();
    assert_eq!(titles, ["House style", "New rules", "Old rules", "Paper"]);
    assert_eq!(press.number(&press.cat, 4).await["number"], 4);
}
