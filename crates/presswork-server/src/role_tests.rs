//! Tests of the roles and of the projects that not all members see.

use std::time::Duration;

use axum::http::StatusCode;
use presswork_api::live::{ClientMessage, ServerMessage};
use presswork_api::{Permission, Permissions, Role};
use presswork_client::Live;
use presswork_sync::TextDocument;
use presswork_text::{ChangeSet, Edit, Position};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::time::timeout;
use uuid::Uuid;

use crate::links::create_organization;
use crate::routes::tests::{app, send};
use crate::routes::{AppState, router};
use crate::testing::{TestDatabase, member, serve, test_database};
use crate::{access, documents, links, sessions};

const ANSWER_TIME: Duration = Duration::from_secs(10);

pub(crate) struct Person {
    pub(crate) id: Uuid,
    pub(crate) token: String,
}

async fn person(pool: &PgPool, organization: Uuid, name: &str) -> Person {
    let email = format!("{}@example.com", name.to_lowercase());
    let id = member(pool, organization, &email, name).await;
    let (token, _) = sessions::start(pool, id, "Laptop").await.unwrap();
    Person { id, token }
}

/// An organization with an administrator, an editor, and a freelancer.
pub(crate) struct Press {
    pub(crate) database: TestDatabase,
    pub(crate) organization: Uuid,
    pub(crate) ann: Person,
    pub(crate) cat: Person,
    pub(crate) bob: Person,
}

impl Press {
    pub(crate) async fn new() -> Option<Self> {
        let database = test_database().await?;
        let pool = &database.pool;
        let organization = create_organization(pool, "Field Press").await.unwrap().id;
        let ann = person(pool, organization, "Ann").await;
        let cat = person(pool, organization, "Cat").await;
        let bob = person(pool, organization, "Bob").await;
        sqlx::query("UPDATE memberships SET role = 'administrator' WHERE user_id = $1")
            .bind(ann.id)
            .execute(pool)
            .await
            .unwrap();
        let press = Self {
            database,
            organization,
            ann,
            cat,
            bob,
        };
        let freelancer = press.role("Freelancer").await;
        press.give(&press.bob, &freelancer).await;
        Some(press)
    }

    pub(crate) async fn call(
        &self,
        person: &Person,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let path = format!("/api/v1{path}");
        send(
            app(&self.database.pool),
            method,
            &path,
            Some(&person.token),
            body,
        )
        .await
    }

    /// Does a request that must succeed.
    pub(crate) async fn done(
        &self,
        person: &Person,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Value {
        let (status, answer) = self.call(person, method, path, body).await;
        assert!(status.is_success(), "{method} {path}: {status} {answer}");
        answer
    }

    pub(crate) async fn status(
        &self,
        person: &Person,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> StatusCode {
        self.call(person, method, path, body).await.0
    }

    async fn roles(&self) -> Vec<Value> {
        let path = format!("/organizations/{}/roles", self.organization);
        let roles = self.done(&self.ann, "GET", &path, None).await;
        roles.as_array().unwrap().clone()
    }

    pub(crate) async fn role(&self, name: &str) -> String {
        let roles = self.roles().await;
        let role = roles.iter().find(|role| role["name"] == name).unwrap();
        id(role)
    }

    pub(crate) async fn give(&self, person: &Person, role: &str) {
        let path = self.membership(person);
        let change = json!({ "role": "member", "role_id": role });
        self.done(&self.ann, "PATCH", &path, Some(change)).await;
    }

    fn membership(&self, person: &Person) -> String {
        format!(
            "/organizations/{}/memberships/{}",
            self.organization, person.id
        )
    }

    pub(crate) async fn edit(&self, role: &str, edit: Value) {
        let path = format!("/roles/{role}");
        self.done(&self.ann, "PATCH", &path, Some(edit)).await;
    }

    pub(crate) async fn project(&self, name: &str) -> String {
        let path = format!("/organizations/{}/projects", self.organization);
        let new = Some(json!({ "name": name }));
        id(&self.done(&self.ann, "POST", &path, new).await)
    }

    pub(crate) async fn document(&self, project: &str) -> String {
        let path = format!("/projects/{project}/documents");
        let new = Some(json!({ "path": "main.typ" }));
        id(&self.done(&self.ann, "POST", &path, new).await)
    }

    async fn assign(&self, project: &str, person: &Person, method: &str) {
        let path = format!("/projects/{project}/members/{}", person.id);
        self.done(&self.ann, method, &path, None).await;
    }

    /// The names in a list that the server gives to the person.
    pub(crate) async fn names(&self, person: &Person, path: &str, field: &str) -> Vec<String> {
        let list = self.done(person, "GET", path, None).await;
        list.as_array()
            .unwrap()
            .iter()
            .map(|item| item[field].as_str().unwrap().to_owned())
            .collect()
    }
}

pub(crate) fn id(item: &Value) -> String {
    item["id"].as_str().unwrap().to_owned()
}

fn has(role: &Value, permission: &str) -> bool {
    let permissions = role["permissions"].as_array().unwrap();
    permissions.iter().any(|found| found == permission)
}

fn ticket(text: &str) -> Value {
    json!({ "anchor": { "start": [1], "end": [2], "quote": "fine paper" }, "text": text })
}

#[tokio::test]
async fn a_new_organization_has_three_ready_roles() {
    let Some(press) = Press::new().await else {
        return;
    };

    let roles = press.roles().await;

    let names: Vec<&str> = roles
        .iter()
        .map(|role| role["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Editor", "Freelancer", "Reviewer"]);
    let (editor, freelancer, reviewer) = (&roles[0], &roles[1], &roles[2]);
    assert_eq!(editor["standard"], true);
    assert_eq!(editor["members"], 1);
    assert_eq!(freelancer["members"], 1);
    let permissions: Permissions = serde_json::from_value(editor["permissions"].clone()).unwrap();
    assert_eq!(permissions, Permissions::of_an_editor());
    assert!(!has(reviewer, "edit_text"));
    assert!(has(reviewer, "see_all_projects"));
    assert!(has(freelancer, "edit_text"));
    assert!(!has(freelancer, "see_all_projects"));
}

#[tokio::test]
async fn a_member_from_before_the_roles_can_do_the_same_as_before() {
    let Some(press) = Press::new().await else {
        return;
    };
    let pool = &press.database.pool;
    sqlx::query("UPDATE memberships SET role_id = NULL")
        .execute(pool)
        .await
        .unwrap();

    let rights = access::rights(pool, press.organization, press.bob.id)
        .await
        .unwrap()
        .unwrap();

    for permission in Permission::ALL {
        let expected = Permissions::of_an_editor().contains(permission);
        assert_eq!(rights.contains(permission), expected, "{permission:?}");
    }
}

#[tokio::test]
async fn a_person_learns_the_own_role_and_its_permissions() {
    let Some(press) = Press::new().await else {
        return;
    };

    let bob = press.done(&press.bob, "GET", "/organizations", None).await;
    let ann = press.done(&press.ann, "GET", "/organizations", None).await;

    assert_eq!(bob[0]["role"], "member");
    assert_eq!(bob[0]["role_name"], "Freelancer");
    assert_eq!(bob[0]["permissions"], json!(["edit_text", "use_chat"]));
    assert_eq!(ann[0]["role"], "administrator");
    assert_eq!(ann[0]["role_name"], Value::Null);
    let all = ann[0]["permissions"].as_array().unwrap().len();
    assert_eq!(all, Permission::ALL.len());
}

#[tokio::test]
async fn only_administrators_see_and_change_the_roles() {
    let Some(press) = Press::new().await else {
        return;
    };
    let roles = format!("/organizations/{}/roles", press.organization);
    let role = format!("/roles/{}", press.role("Reviewer").await);
    let project = press.project("Atlas").await;
    let assignment = format!("/projects/{project}/members/{}", press.cat.id);
    let projects = format!("{}/projects", press.membership(&press.bob));

    for (method, path, body) in [
        ("GET", &roles, None),
        ("POST", &roles, Some(json!({ "name": "Proofreader" }))),
        ("PATCH", &role, Some(json!({ "name": "Proofreader" }))),
        ("DELETE", &role, None),
        ("PUT", &assignment, None),
        ("DELETE", &assignment, None),
        ("GET", &projects, None),
    ] {
        let status = press.status(&press.cat, method, path, body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}");
    }
}

#[tokio::test]
async fn an_administrator_makes_changes_and_deletes_a_role() {
    let Some(press) = Press::new().await else {
        return;
    };
    let roles = format!("/organizations/{}/roles", press.organization);
    let new = json!({ "name": " Proofreader ", "permissions": ["see_all_projects"] });

    let role = press.done(&press.ann, "POST", &roles, Some(new)).await;
    let path = format!("/roles/{}", id(&role));
    let edit = json!({
        "name": "Copy editor",
        "allow": ["edit_text", "use_chat"],
        "refuse": ["see_all_projects"],
    });
    let changed = press.done(&press.ann, "PATCH", &path, Some(edit)).await;
    press.done(&press.ann, "DELETE", &path, None).await;

    assert_eq!(role["name"], "Proofreader");
    assert_eq!(role["permissions"], json!(["see_all_projects"]));
    assert_eq!(changed["name"], "Copy editor");
    assert_eq!(changed["permissions"], json!(["edit_text", "use_chat"]));
    assert_eq!(press.roles().await.len(), 3);
}

#[tokio::test]
async fn a_role_needs_a_free_name_and_known_permissions() {
    let Some(press) = Press::new().await else {
        return;
    };
    let roles = format!("/organizations/{}/roles", press.organization);
    let reviewer = format!("/roles/{}", press.role("Reviewer").await);

    for (method, path, body, expected) in [
        (
            "POST",
            &roles,
            json!({ "name": "EDITOR" }),
            StatusCode::CONFLICT,
        ),
        (
            "POST",
            &roles,
            json!({ "name": "  " }),
            StatusCode::BAD_REQUEST,
        ),
        (
            "POST",
            &roles,
            json!({ "name": "a\nb" }),
            StatusCode::BAD_REQUEST,
        ),
        (
            "PATCH",
            &reviewer,
            json!({ "name": "freelancer" }),
            StatusCode::CONFLICT,
        ),
        (
            "PATCH",
            &reviewer,
            json!({ "allow": ["print_money"] }),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let status = press
            .status(&press.ann, method, path, Some(body.clone()))
            .await;
        assert_eq!(status, expected, "{method} {body}");
    }
}

#[tokio::test]
async fn a_change_of_a_role_keeps_a_permission_that_this_version_does_not_know() {
    let Some(press) = Press::new().await else {
        return;
    };
    let pool = &press.database.pool;
    let reviewer = press.role("Reviewer").await;
    sqlx::query(
        "UPDATE roles SET permissions = array_append(permissions, 'print_money') WHERE name = $1",
    )
    .bind("Reviewer")
    .execute(pool)
    .await
    .unwrap();

    press
        .edit(&reviewer, json!({ "refuse": ["use_chat"] }))
        .await;

    let kept: Vec<String> =
        sqlx::query_scalar("SELECT unnest(permissions) FROM roles WHERE id = $1")
            .bind(reviewer.parse::<Uuid>().unwrap())
            .fetch_all(pool)
            .await
            .unwrap();
    assert!(kept.contains(&"print_money".to_owned()));
    assert!(!kept.contains(&"use_chat".to_owned()));
}

#[tokio::test]
async fn a_role_that_a_person_or_an_invite_has_stays() {
    let Some(press) = Press::new().await else {
        return;
    };
    let editor = format!("/roles/{}", press.role("Editor").await);
    let freelancer = format!("/roles/{}", press.role("Freelancer").await);
    let reviewer = press.role("Reviewer").await;
    let invites = format!("/organizations/{}/invites", press.organization);
    let invite = json!({
        "email": "dee@example.com", "role": "member", "role_id": reviewer
    });
    press.done(&press.ann, "POST", &invites, Some(invite)).await;
    let reviewer = format!("/roles/{reviewer}");

    for role in [&editor, &freelancer, &reviewer] {
        let status = press.status(&press.ann, "DELETE", role, None).await;
        assert_eq!(status, StatusCode::CONFLICT, "{role}");
    }
    let open = press.done(&press.ann, "GET", &invites, None).await;
    let open = format!("{invites}/{}", id(&open[0]));
    press.done(&press.ann, "DELETE", &open, None).await;
    press.done(&press.ann, "DELETE", &reviewer, None).await;
}

#[tokio::test]
async fn an_invite_gives_its_role_to_the_new_member() {
    let Some(press) = Press::new().await else {
        return;
    };
    let invites = format!("/organizations/{}/invites", press.organization);
    let freelancer = press.role("Freelancer").await;
    let invite = json!({
        "email": "dee@example.com", "role": "member", "role_id": freelancer
    });

    let made = press.done(&press.ann, "POST", &invites, Some(invite)).await;
    let accept = format!("/invites/{}/accept", made["token"].as_str().unwrap());
    let new = json!({ "name": "Dee", "password": "correct horse battery", "device": "Laptop" });
    press.done(&press.ann, "POST", &accept, Some(new)).await;

    let path = format!("/organizations/{}/memberships", press.organization);
    let members = press.done(&press.ann, "GET", &path, None).await;
    let members = members.as_array().unwrap();
    let dee = members.iter().find(|one| one["name"] == "Dee").unwrap();
    assert_eq!(dee["role_id"], json!(freelancer));
}

#[tokio::test]
async fn a_role_of_a_different_organization_is_refused() {
    let Some(press) = Press::new().await else {
        return;
    };
    let pool = &press.database.pool;
    let other = create_organization(pool, "Binders Guild").await.unwrap().id;
    let foreign: Uuid =
        sqlx::query_scalar("SELECT id FROM roles WHERE organization_id = $1 LIMIT 1")
            .bind(other)
            .fetch_one(pool)
            .await
            .unwrap();
    let change = json!({ "role": "member", "role_id": foreign });
    let invite = json!({ "email": "dee@example.com", "role": "member", "role_id": foreign });
    let membership = press.membership(&press.cat);
    let invites = format!("/organizations/{}/invites", press.organization);
    let role = format!("/roles/{foreign}");

    for (method, path, body, expected) in [
        ("PATCH", &membership, change, StatusCode::BAD_REQUEST),
        ("POST", &invites, invite, StatusCode::BAD_REQUEST),
        (
            "PATCH",
            &role,
            json!({ "name": "Mine" }),
            StatusCode::NOT_FOUND,
        ),
    ] {
        let status = press.status(&press.ann, method, path, Some(body)).await;
        assert_eq!(status, expected, "{method} {path}");
    }
}

#[tokio::test]
async fn a_client_that_does_not_know_the_roles_does_not_change_the_role_of_a_member() {
    let Some(press) = Press::new().await else {
        return;
    };
    let path = press.membership(&press.bob);
    let change = |role: &str| Some(json!({ "role": role }));

    let same = press
        .done(&press.ann, "PATCH", &path, change("member"))
        .await;
    press
        .done(&press.ann, "PATCH", &path, change("administrator"))
        .await;
    let back = press
        .done(&press.ann, "PATCH", &path, change("member"))
        .await;

    assert_eq!(same["role_id"], json!(press.role("Freelancer").await));
    assert_eq!(back["role_id"], json!(press.role("Editor").await));
}

/// Everything that one project can have.
struct Book {
    project: String,
    document: String,
    ticket: String,
    task: String,
    item: String,
    revision: String,
    file: String,
    proof: String,
    request: String,
}

impl Book {
    async fn new(press: &Press, name: &str) -> Self {
        let ann = &press.ann;
        let project = press.project(name).await;
        let document = press.document(&project).await;
        let mut text = TextDocument::new();
        let words = ChangeSet::new(0, [Edit::insert(Position::new(0), "fine paper")]).unwrap();
        let data = text.apply(&words, None).unwrap();
        let pool = &press.database.pool;
        documents::append_update(pool, document.parse().unwrap(), ann.id, &data)
            .await
            .unwrap();
        let path = format!("/documents/{document}/tickets");
        let ticket = press
            .done(ann, "POST", &path, Some(ticket("Which paper?")))
            .await;
        let path = format!("/projects/{project}/tasks");
        let new = json!({ "title": "Order the paper", "checklist": ["Ask for a sample"] });
        let task = press.done(ann, "POST", &path, Some(new)).await;
        let path = format!("/projects/{project}/revisions");
        let new = json!({ "message": "First proofs" });
        let revision = press.done(ann, "POST", &path, Some(new)).await;
        let path = format!("/projects/{project}/proofs");
        let new = json!({ "title": "Proofs", "pages": ["1"] });
        let proof = press.done(ann, "POST", &path, Some(new)).await;
        let path = format!("/projects/{project}/permission-requests");
        let ask = json!({ "permission": "see_price" });
        press.done(&press.cat, "POST", &path, Some(ask)).await;
        let request: Uuid =
            sqlx::query_scalar("SELECT id FROM permission_requests WHERE project_id = $1")
                .bind(project.parse::<Uuid>().unwrap())
                .fetch_one(pool)
                .await
                .unwrap();
        let file = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO project_files (id, project_id, path, size, sha256, created_by) \
             VALUES ($1, $2, 'images/mill.png', 4, '\\xab', $3)",
        )
        .bind(file)
        .bind(project.parse::<Uuid>().unwrap())
        .bind(ann.id)
        .execute(pool)
        .await
        .unwrap();
        Self {
            document,
            ticket: id(&ticket),
            item: id(&task["checklist"][0]),
            task: id(&task),
            revision: id(&revision),
            file: file.to_string(),
            proof: id(&proof["proof"]),
            request: request.to_string(),
            project,
        }
    }

    /// The path of a request with the IDs of this book. Nothing for a path that is not about a
    /// project.
    fn path(&self, pattern: &str, person: &Person) -> Option<String> {
        let kind = pattern.split('/').nth(3)?;
        let id = match kind {
            "projects" => &self.project,
            "documents" => &self.document,
            "tickets" => &self.ticket,
            "tasks" => &self.task,
            "revisions" => &self.revision,
            "project-files" => &self.file,
            "proofs" => &self.proof,
            "permission-requests" => &self.request,
            _ => return None,
        };
        let path = pattern
            .replace("{id}", id)
            .replace("{user}", &person.id.to_string())
            .replace("{item}", &self.item)
            .replace("{document}", &self.document)
            .replace("{sequence}", "1")
            .replace("{page}", "1");
        pattern
            .contains("{id}")
            .then(|| path.replacen("/api/v1", "", 1))
    }
}

/// A valid body for each request about a project that needs one.
fn body(method: &str, pattern: &str) -> Option<Value> {
    let pattern = pattern.strip_prefix("/api/v1").unwrap();
    Some(match (method, pattern) {
        ("patch", "/projects/{id}") => json!({ "name": "Atlas" }),
        ("put", "/projects/{id}/state") => json!({ "state": "archived" }),
        ("put", "/projects/{id}/stage") => json!({ "stage": "editing" }),
        ("post", "/projects/{id}/tasks") => json!({ "title": "Order the glue" }),
        ("post", "/projects/{id}/tasks/batch") => json!({ "tasks": [{ "title": "Glue" }] }),
        ("post", "/projects/{id}/documents") => json!({ "path": "notes.typ" }),
        ("post", "/projects/{id}/revisions") => json!({ "message": "Second proofs" }),
        ("post", "/projects/{id}/isbns") => json!({ "form": "print" }),
        ("post", "/projects/{id}/proofs") => json!({ "title": "Proofs", "pages": ["1"] }),
        ("post", "/projects/{id}/permission-requests") => json!({ "permission": "see_price" }),
        ("post", "/permission-requests/{id}/answer") => json!({ "answer": "day" }),
        ("patch", "/documents/{id}" | "/project-files/{id}") => json!({ "path": "b.typ" }),
        ("post", "/documents/{id}/tickets") => ticket("Which glue?"),
        ("patch", "/tickets/{id}") => json!({ "state": "resolved" }),
        ("patch", "/tasks/{id}") => json!({ "title": "Order the thread" }),
        ("post", "/tasks/{id}/checklist") => json!({ "text": "Ask for a price" }),
        ("patch", "/tasks/{id}/checklist/{item}") => json!({ "done": true }),
        ("post", "/tickets/{id}/comments" | "/tasks/{id}/comments") => json!({ "text": "Yes." }),
        _ => return None,
    })
}

#[tokio::test]
async fn each_route_answers_for_a_hidden_project_as_for_a_missing_one() {
    let Some(press) = Press::new().await else {
        return;
    };
    let book = Book::new(&press, "Atlas").await;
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
        let Some(path) = book.path(pattern, &press.bob) else {
            continue;
        };
        for method in methods.as_object().unwrap().keys() {
            let method_name = method.to_uppercase();
            let path = match (method.as_str(), pattern.as_str()) {
                ("put", "/api/v1/projects/{id}/files") => format!("{path}?path=a.png"),
                _ => path.clone(),
            };
            let (status, answer) = press
                .call(&press.bob, &method_name, &path, body(method, pattern))
                .await;
            assert_eq!(
                status,
                StatusCode::NOT_FOUND,
                "{method} {pattern}: {answer}"
            );
            tried += 1;
        }
    }

    assert!(tried > 40, "only {tried} requests are about a project");
    for pattern in ["/projects/{id}/documents", "/tasks/{id}/comments"] {
        let path = book.path(&format!("/api/v1{pattern}"), &press.bob).unwrap();
        let status = press.status(&press.cat, "GET", &path, None).await;
        assert_eq!(status, StatusCode::OK, "{pattern}");
    }
}

#[tokio::test]
async fn no_list_shows_a_project_before_it_is_assigned() {
    let Some(press) = Press::new().await else {
        return;
    };
    let atlas = Book::new(&press, "Atlas").await;
    let stage = format!("/projects/{}/stage", atlas.project);
    let editing = Some(json!({ "stage": "editing" }));
    press.done(&press.ann, "PUT", &stage, editing).await;
    let comments = format!("/tickets/{}/comments", atlas.ticket);
    let mention = Some(json!({ "text": "@Bob look at #2." }));
    press.done(&press.ann, "POST", &comments, mention).await;
    sqlx::query("UPDATE tasks SET assignee_id = $1")
        .bind(press.bob.id)
        .execute(&press.database.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE tickets SET assignee_id = $1")
        .bind(press.bob.id)
        .execute(&press.database.pool)
        .await
        .unwrap();
    let organization = press.organization;
    let lists = [
        format!("/organizations/{organization}/projects"),
        format!("/organizations/{organization}/stages"),
        "/tasks".to_owned(),
        "/tickets".to_owned(),
        "/book-status?today=2027-01-01".to_owned(),
    ];

    for list in &lists {
        let found = press.done(&press.bob, "GET", list, None).await;
        assert_eq!(found, json!([]), "{list}");
    }
    let number = format!("/organizations/{organization}/numbers/1");
    let status = press.status(&press.bob, "GET", &number, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    press.assign(&atlas.project, &press.bob, "PUT").await;

    for list in &lists {
        let found = press.done(&press.bob, "GET", list, None).await;
        assert_eq!(found.as_array().unwrap().len(), 1, "{list}");
    }
    press.done(&press.bob, "GET", &number, None).await;
}

#[tokio::test]
async fn a_number_does_not_name_a_ticket_of_a_hidden_project_that_mentions_it() {
    let Some(press) = Press::new().await else {
        return;
    };
    let notes = Book::new(&press, "Field Notes").await;
    let atlas = Book::new(&press, "Atlas").await;
    press.assign(&notes.project, &press.bob, "PUT").await;
    let comments = format!("/tickets/{}/comments", atlas.ticket);
    let mention = Some(json!({ "text": "The same as #1." }));
    press.done(&press.ann, "POST", &comments, mention).await;
    let number = format!("/organizations/{}/numbers/1", press.organization);

    let bob = press.done(&press.bob, "GET", &number, None).await;
    let cat = press.done(&press.cat, "GET", &number, None).await;

    assert_eq!(bob["backlinks"], json!([]));
    assert_eq!(cat["backlinks"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_mention_reaches_only_a_person_who_sees_the_project() {
    let Some(press) = Press::new().await else {
        return;
    };
    let atlas = Book::new(&press, "Atlas").await;
    let comments = format!("/tickets/{}/comments", atlas.ticket);
    let mention = json!({ "text": "@Bob which paper?" });
    let inbox = "/notifications?tasks=true";

    let first = Some(mention.clone());
    press.done(&press.ann, "POST", &comments, first).await;
    assert_eq!(press.names(&press.bob, inbox, "kind").await, [""; 0]);
    press.assign(&atlas.project, &press.bob, "PUT").await;
    press
        .done(&press.ann, "POST", &comments, Some(mention))
        .await;

    assert_eq!(press.names(&press.bob, inbox, "kind").await, ["mentioned"]);
    press.assign(&atlas.project, &press.bob, "DELETE").await;
    assert_eq!(press.names(&press.bob, inbox, "kind").await, [""; 0]);
}

#[tokio::test]
async fn only_a_person_who_sees_the_project_gets_its_tasks_and_tickets() {
    let Some(press) = Press::new().await else {
        return;
    };
    let atlas = Book::new(&press, "Atlas").await;
    let requests = [
        ("PATCH", format!("/tasks/{}", atlas.task)),
        ("PATCH", format!("/tickets/{}", atlas.ticket)),
    ];
    let give = json!({ "assignee_id": press.bob.id });
    let people = format!("/projects/{}/members", atlas.project);

    for (method, path) in &requests {
        let status = press
            .status(&press.ann, method, path, Some(give.clone()))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
    }
    assert_eq!(
        press.names(&press.cat, &people, "name").await,
        ["Ann", "Cat"]
    );

    press.assign(&atlas.project, &press.bob, "PUT").await;

    for (method, path) in &requests {
        press
            .done(&press.ann, method, path, Some(give.clone()))
            .await;
    }
    let names = press.names(&press.bob, &people, "name").await;
    assert_eq!(names, ["Ann", "Bob", "Cat"]);
}

#[tokio::test]
async fn an_archived_project_shows_only_to_those_who_see_it() {
    let Some(press) = Press::new().await else {
        return;
    };
    let atlas = press.project("Atlas").await;
    let state = format!("/projects/{atlas}/state");
    let archived = Some(json!({ "state": "archived" }));
    press.done(&press.ann, "PUT", &state, archived).await;
    let removed = format!("/organizations/{}/removed", press.organization);

    let bob = press.done(&press.bob, "GET", &removed, None).await;
    let cat = press.done(&press.cat, "GET", &removed, None).await;

    assert_eq!(bob["projects"], json!([]));
    assert_eq!(cat["projects"][0]["name"], "Atlas");
}

#[tokio::test]
async fn a_member_who_comes_back_has_no_assigned_projects() {
    let Some(press) = Press::new().await else {
        return;
    };
    let pool = &press.database.pool;
    let atlas = press.project("Atlas").await;
    press.assign(&atlas, &press.bob, "PUT").await;
    let assigned = format!("{}/projects", press.membership(&press.bob));
    let before = press.done(&press.ann, "GET", &assigned, None).await;

    let membership = press.membership(&press.bob);
    press.done(&press.ann, "DELETE", &membership, None).await;
    sqlx::query(
        "INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, 'member')",
    )
    .bind(press.organization)
    .bind(press.bob.id)
    .execute(pool)
    .await
    .unwrap();

    assert_eq!(before, json!([atlas]));
    let after = press.done(&press.ann, "GET", &assigned, None).await;
    assert_eq!(after, json!([]));
}

#[tokio::test]
async fn the_activity_list_has_the_roles_and_the_assigned_projects() {
    let Some(press) = Press::new().await else {
        return;
    };
    let atlas = press.project("Atlas").await;
    press.assign(&atlas, &press.bob, "PUT").await;
    press.assign(&atlas, &press.bob, "PUT").await;
    press.assign(&atlas, &press.bob, "DELETE").await;
    let audit = format!("/organizations/{}/audit", press.organization);

    let events = press
        .done(&press.ann, "GET", &format!("{audit}?roles=true"), None)
        .await;
    let older = press.names(&press.ann, &audit, "action").await;

    let found: Vec<[&str; 3]> = events
        .as_array()
        .unwrap()
        .iter()
        .map(|event| ["action", "subject", "detail"].map(|field| event[field].as_str().unwrap()))
        .collect();
    assert_eq!(
        found,
        [
            ["project_unassigned", "Bob", "Atlas"],
            ["project_assigned", "Bob", "Atlas"],
            ["role_changed", "Bob", "Freelancer"],
        ]
    );
    assert_eq!(older, ["role_changed"]);
}

/// The live connection of a person to one server of the press.
pub(crate) struct Wire {
    live: Live,
    pub(crate) text: TextDocument,
    pub(crate) document: Uuid,
}

impl Wire {
    pub(crate) async fn open(server: &str, person: &Person, document: &str) -> Self {
        let mut wire = Self {
            live: Live::connect(server, &person.token).await.unwrap(),
            text: TextDocument::new(),
            document: document.parse().unwrap(),
        };
        wire.say(&ClientMessage::Subscribe {
            document: wire.document,
            version: wire.text.version(),
        })
        .await;
        let ServerMessage::Subscribed { data, .. } = wire.next().await else {
            panic!("the server did not send the document");
        };
        wire.text.import(&data).unwrap();
        wire
    }

    pub(crate) async fn say(&mut self, message: &ClientMessage) {
        self.live.send(message).await.unwrap();
    }

    pub(crate) async fn next(&mut self) -> ServerMessage {
        timeout(ANSWER_TIME, self.live.receive())
            .await
            .expect("the server answered in time")
            .unwrap()
            .expect("the connection is open")
    }

    /// Writes a word, and gives the answer of the server.
    pub(crate) async fn write(&mut self, word: &str) -> ServerMessage {
        let length = self.text.text().len();
        let change = ChangeSet::new(length, [Edit::insert(Position::new(0), word)]).unwrap();
        let data = self.text.apply(&change, None).unwrap();
        self.say(&ClientMessage::Updates {
            document: self.document,
            id: 1,
            data,
        })
        .await;
        self.next().await
    }
}

pub(crate) fn code(message: &ServerMessage) -> &str {
    match message {
        ServerMessage::Error { code, .. } => code,
        other => panic!("an error was expected, not {other:?}"),
    }
}

/// A server that answers the requests and the live connections from the same state.
pub(crate) async fn running(press: &Press) -> (String, axum::Router) {
    let library = crate::library::Library::in_memory().unwrap();
    let state = AppState::new(press.database.pool.clone(), library);
    let router = router(state);
    (serve(router.clone()).await, router)
}

pub(crate) async fn administer(
    press: &Press,
    router: &axum::Router,
    method: &str,
    path: &str,
    body: Value,
) {
    let path = format!("/api/v1{path}");
    let token = Some(press.ann.token.as_str());
    let (status, answer) = send(router.clone(), method, &path, token, Some(body)).await;
    assert!(status.is_success(), "{method} {path}: {status} {answer}");
}

#[tokio::test]
async fn a_switch_applies_at_once_to_a_person_who_writes() {
    let Some(press) = Press::new().await else {
        return;
    };
    let atlas = press.project("Atlas").await;
    let document = press.document(&atlas).await;
    let editor = format!("/roles/{}", press.role("Editor").await);
    let (server, router) = running(&press).await;
    let mut cat = Wire::open(&server, &press.cat, &document).await;
    assert!(matches!(cat.write("one ").await, ServerMessage::Ack { .. }));

    let off = json!({ "refuse": ["edit_text"] });
    administer(&press, &router, "PATCH", &editor, off).await;
    let changed = ServerMessage::AccessChanged {
        organization: press.organization,
    };
    assert_eq!(cat.next().await, changed);
    assert_eq!(code(&cat.write("two ").await), "forbidden");

    let on = json!({ "allow": ["edit_text"] });
    administer(&press, &router, "PATCH", &editor, on).await;
    assert_eq!(cat.next().await, changed);
    assert!(matches!(
        cat.write("three ").await,
        ServerMessage::Ack { .. }
    ));
}

#[tokio::test]
async fn a_person_who_loses_a_project_gets_no_more_of_its_text() {
    let Some(press) = Press::new().await else {
        return;
    };
    let atlas = press.project("Atlas").await;
    let document = press.document(&atlas).await;
    press.assign(&atlas, &press.bob, "PUT").await;
    let (server, router) = running(&press).await;
    let mut bob = Wire::open(&server, &press.bob, &document).await;
    let mut cat = Wire::open(&server, &press.cat, &document).await;
    assert!(matches!(cat.write("one ").await, ServerMessage::Ack { .. }));
    assert!(matches!(bob.next().await, ServerMessage::Updates { .. }));

    let assignment = format!("/projects/{atlas}/members/{}", press.bob.id);
    administer(&press, &router, "DELETE", &assignment, json!({})).await;
    assert!(matches!(
        bob.next().await,
        ServerMessage::AccessChanged { .. }
    ));
    assert!(matches!(cat.write("two ").await, ServerMessage::Ack { .. }));

    // The next message is the answer to the own change, so the change of Cat did not come.
    assert_eq!(code(&bob.write("three ").await), "invalid_request");
    bob.say(&ClientMessage::Subscribe {
        document: bob.document,
        version: Vec::new(),
    })
    .await;
    assert_eq!(code(&bob.next().await), "not_found");
}

#[tokio::test]
async fn a_new_project_is_reported_at_once_to_the_other_persons() {
    let Some(press) = Press::new().await else {
        return;
    };
    let atlas = press.project("Atlas").await;
    let document = press.document(&atlas).await;
    let (server, router) = running(&press).await;
    let mut cat = Wire::open(&server, &press.cat, &document).await;

    let path = format!("/organizations/{}/projects", press.organization);
    let new = json!({ "name": "Field Notes" });
    administer(&press, &router, "POST", &path, new).await;

    let told = ServerMessage::ProjectsChanged {
        organization: press.organization,
    };
    assert_eq!(cat.next().await, told);
    assert_eq!(
        press.names(&press.cat, &path, "name").await,
        ["Atlas", "Field Notes"]
    );
}

#[tokio::test]
async fn a_change_in_a_hidden_project_is_not_reported() {
    let Some(press) = Press::new().await else {
        return;
    };
    let atlas = press.project("Atlas").await;
    let notes = press.project("Field Notes").await;
    let document = press.document(&notes).await;
    press.assign(&notes, &press.bob, "PUT").await;
    let (server, router) = running(&press).await;
    let mut bob = Wire::open(&server, &press.bob, &document).await;

    for project in [&atlas, &notes] {
        let path = format!("/projects/{project}/documents");
        let new = json!({ "path": "chapters/one.typ" });
        administer(&press, &router, "POST", &path, new).await;
    }

    let told = ServerMessage::FilesChanged {
        project: notes.parse().unwrap(),
    };
    assert_eq!(bob.next().await, told);
}

#[tokio::test]
async fn a_person_with_assigned_projects_has_only_the_channels_with_this_person() {
    let Some(press) = Press::new().await else {
        return;
    };
    let organization = press.organization;
    let channels = format!("/organizations/{organization}/channels");
    let open = json!({ "name": "Atlas", "private": false });
    let open = press.done(&press.ann, "POST", &channels, Some(open)).await;
    let closed = json!({ "name": "Paper", "private": true });
    let closed = press
        .done(&press.ann, "POST", &channels, Some(closed))
        .await;
    let members = format!("/channels/{}/members", id(&closed));
    let add = Some(json!({ "members": [press.bob.id] }));
    press.done(&press.ann, "POST", &members, add).await;

    let bob = press.names(&press.bob, &channels, "name").await;
    let cat = press.names(&press.cat, &channels, "name").await;
    let messages = format!("/channels/{}/messages", id(&open));
    let hello = Some(json!({ "text": "Hello" }));
    let status = press.status(&press.bob, "POST", &messages, hello).await;

    assert_eq!(bob, ["Paper"]);
    assert_eq!(cat, ["general", "Atlas"]);
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_person_who_loses_the_chat_hears_no_more_messages() {
    let Some(press) = Press::new().await else {
        return;
    };
    let atlas = press.project("Atlas").await;
    let document = press.document(&atlas).await;
    let editor = format!("/roles/{}", press.role("Editor").await);
    let (server, router) = running(&press).await;
    let mut cat = Wire::open(&server, &press.cat, &document).await;
    let organization = press.organization;
    let join = ClientMessage::Join {
        organization,
        channel: None,
    };
    cat.say(&join).await;
    let ServerMessage::Joined { channel, .. } = cat.next().await else {
        panic!("the person is not in the chat");
    };

    let off = json!({ "refuse": ["use_chat"] });
    administer(&press, &router, "PATCH", &editor, off).await;
    let messages = format!("/channels/{channel}/messages");
    let hello = json!({ "text": "Hello" });
    administer(&press, &router, "POST", &messages, hello).await;

    assert!(matches!(
        cat.next().await,
        ServerMessage::AccessChanged { .. }
    ));
    cat.say(&join).await;
    assert_eq!(code(&cat.next().await), "forbidden");
}

#[tokio::test]
async fn a_role_without_the_library_reads_no_works() {
    let Some(press) = Press::new().await else {
        return;
    };
    let works = format!("/organizations/{}/works", press.organization);

    let bob = press.status(&press.bob, "GET", &works, None).await;
    let cat = press.status(&press.cat, "GET", &works, None).await;

    assert_eq!(bob, StatusCode::FORBIDDEN);
    assert_eq!(cat, StatusCode::OK);
}

#[tokio::test]
async fn an_invite_for_an_administrator_has_no_role_of_the_organization() {
    let Some(press) = Press::new().await else {
        return;
    };
    let pool = &press.database.pool;
    let freelancer = press.role("Freelancer").await.parse().unwrap();

    links::invite_to_role(
        pool,
        press.organization,
        "bob@example.com",
        Role::Administrator,
        Some(freelancer),
    )
    .await
    .unwrap();

    let stored: Option<Uuid> = sqlx::query_scalar("SELECT role_id FROM invites")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(stored, None);
}
