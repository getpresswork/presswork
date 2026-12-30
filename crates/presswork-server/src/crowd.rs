//! Twenty persons edit the same two files at the same time.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use presswork_api::Role;
use presswork_api::live::{ClientMessage, Presence, Selection as Shown, ServerMessage};
use presswork_client::Live;
use presswork_sync::TextDocument;
use presswork_text::{
    ChangeSet, Document, Edit, Position, Selection, Suggestion, SuggestionKind, Transaction,
};
use sqlx::PgPool;
use tokio::sync::Barrier;
use tokio::time::timeout;
use uuid::Uuid;

use crate::accounts::create_user;
use crate::documents::create_document;
use crate::library::Library;
use crate::links::create_organization;
use crate::routes::{AppState, router};
use crate::sessions;
use crate::testing::{serve, test_database};
use crate::work::create_project;

const PERSONS: usize = 20;
const STEPS: usize = 40;
const ANSWER_TIME: Duration = Duration::from_secs(60);
const CHAPTER: &str = "= Ink\n\nHere: \n\nThe oil must dry before the second color. Größe 12 pt.\n";

/// The same numbers in each run, so a fault comes back in the next run.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(limit).unwrap()).unwrap()
    }
}

struct File {
    id: Uuid,
    shared: TextDocument,
    editor: Document,
    sent: u64,
    acknowledged: u64,
}

enum Action {
    Typed(String),
    Deleted(String),
}

struct Person {
    name: String,
    token: String,
    random: Random,
    files: Vec<File>,
    /// The words that this person has in the text, and the words that must not be there.
    words: BTreeSet<(usize, String)>,
    gone: BTreeSet<(usize, String)>,
    actions: Vec<Vec<Action>>,
    letters: Vec<char>,
    word: String,
    file: usize,
    clock: Instant,
}

impl Person {
    fn new(number: usize, token: String, documents: &[Uuid]) -> Self {
        let files = documents.iter().map(|id| File {
            id: *id,
            shared: TextDocument::new(),
            editor: Document::new(""),
            sent: 0,
            acknowledged: 0,
        });
        Self {
            name: format!("{number:02}"),
            token,
            random: Random(0x9E37_79B9 + u64::try_from(number).unwrap() * 7919),
            files: files.collect(),
            words: BTreeSet::new(),
            gone: BTreeSet::new(),
            actions: documents.iter().map(|_| Vec::new()).collect(),
            letters: Vec::new(),
            word: String::new(),
            file: 0,
            clock: Instant::now(),
        }
    }

    fn text(&self) -> String {
        self.files[self.file].editor.buffer().to_string()
    }

    fn change(&mut self, edits: Vec<Edit>, cursor: Option<usize>) -> Option<ClientMessage> {
        let editor = &mut self.files[self.file].editor;
        let changes = ChangeSet::new(editor.buffer().len(), edits).unwrap();
        let mut transaction = Transaction::new(changes.clone());
        if let Some(cursor) = cursor {
            transaction = transaction.with_selection(Selection::cursor(Position::new(cursor)));
        }
        self.clock += Duration::from_millis(100);
        editor.apply(transaction, self.clock).unwrap();
        self.share(&changes)
    }

    fn share(&mut self, changes: &ChangeSet) -> Option<ClientMessage> {
        let file = &mut self.files[self.file];
        let suggestions = file.editor.suggestions();
        let data = file.shared.apply(changes, Some(suggestions)).unwrap();
        file.message(data)
    }

    fn step(&mut self) -> Option<ClientMessage> {
        if let Some(letter) = self.letters.pop() {
            let at = self.files[self.file]
                .editor
                .selection()
                .primary()
                .head
                .offset();
            let message = self.change(
                vec![Edit::insert(Position::new(at), letter)],
                Some(at + letter.len_utf8()),
            );
            if self.letters.is_empty() {
                self.files[self.file].editor.break_group();
                self.words.insert((self.file, self.word.clone()));
                self.actions[self.file].push(Action::Typed(self.word.clone()));
            }
            return message;
        }
        match self.random.below(10) {
            0 | 1 => self.delete_a_word(),
            2 => self.undo(),
            3 => self.suggest(),
            _ => {
                self.start_a_word();
                None
            }
        }
    }

    fn start_a_word(&mut self) {
        self.file = self.random.below(self.files.len());
        let text = self.text();
        // Most persons write at the same place.
        let place = if self.random.below(3) > 0 {
            text.find("Here: ").unwrap() + "Here: ".len()
        } else {
            text.len()
        };
        self.change(Vec::new(), Some(place));
        self.files[self.file].editor.break_group();
        self.word = format!("«{}.{}é» ", self.name, self.words.len() + self.gone.len());
        self.letters = self.word.chars().rev().collect();
    }

    fn delete_a_word(&mut self) -> Option<ClientMessage> {
        let words = self.words.len();
        let (file, word) = self
            .words
            .iter()
            .nth(self.random.below(words.max(1)))?
            .clone();
        self.file = file;
        // The word of another person can be inside this word. Then it stays.
        let start = self.text().find(&word)?;
        let range = Position::new(start)..Position::new(start + word.len());
        self.files[file].editor.break_group();
        let message = self.change(vec![Edit::delete(range)], None);
        self.files[file].editor.break_group();
        self.words.remove(&(file, word.clone()));
        self.gone.insert((file, word.clone()));
        self.actions[file].push(Action::Deleted(word));
        message
    }

    fn undo(&mut self) -> Option<ClientMessage> {
        let action = self.actions[self.file].pop()?;
        let changes = self.files[self.file].editor.undo().unwrap().unwrap();
        let (from, to, word) = match action {
            Action::Typed(word) => (&mut self.words, &mut self.gone, word),
            Action::Deleted(word) => (&mut self.gone, &mut self.words, word),
        };
        from.remove(&(self.file, word.clone()));
        to.insert((self.file, word));
        self.share(&changes)
    }

    fn suggest(&mut self) -> Option<ClientMessage> {
        let editor = &mut self.files[self.file].editor;
        let start = editor.buffer().to_string().find("The oil")?;
        let mut suggestions = editor.suggestions().to_vec();
        if suggestions.pop().is_none() {
            suggestions.push(Suggestion {
                kind: SuggestionKind::Deletion,
                range: Position::new(start)..Position::new(start + "The oil".len()),
                author: self.name.clone(),
                time: 1,
            });
        }
        // A suggestion is not a part of the actions that this test takes back.
        let changes = ChangeSet::empty(editor.buffer().len());
        editor.apply_remote(&changes, Some(suggestions)).unwrap();
        self.share(&changes)
    }

    fn cursor(&self) -> Option<ClientMessage> {
        let file = &self.files[self.file];
        let head = file.editor.selection().primary().head;
        let cursor = file.shared.cursor(head)?;
        Some(ClientMessage::Presence {
            document: file.id,
            presence: Presence {
                selections: vec![Shown {
                    anchor: cursor.clone(),
                    head: cursor.clone(),
                }],
                view: Some(cursor),
                following: None,
            },
        })
    }

    async fn connect(&mut self, server: &str) -> Live {
        let mut live = Live::connect(server, &self.token).await.unwrap();
        for number in 0..self.files.len() {
            self.subscribe(&mut live, number).await;
        }
        live
    }

    /// Asks for a file, and waits for the answer. The value is the text before the answer.
    async fn subscribe(&mut self, live: &mut Live, number: usize) -> String {
        let file = &mut self.files[number];
        file.acknowledged = file.sent;
        let (id, version) = (file.id, file.shared.version());
        live.send(&ClientMessage::Subscribe {
            document: id,
            version,
        })
        .await
        .unwrap();
        loop {
            let before = self.files[number].shared.text();
            let message = next(live).await;
            let ServerMessage::Subscribed {
                document,
                version,
                data,
            } = message
            else {
                self.receive(message);
                continue;
            };
            assert_eq!(document, id);
            self.files[number].import(&data);
            let missing = self.files[number].shared.updates_since(&version).unwrap();
            if let Some(message) = self.files[number].message(missing) {
                live.send(&message).await.unwrap();
            }
            return before;
        }
    }

    fn receive(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::Updates { document, data } => self.file(document).import(&data),
            ServerMessage::Ack { document, id } => self.file(document).acknowledged = id,
            ServerMessage::Presence { .. } | ServerMessage::Left { .. } => {}
            other => panic!("{}: an unexpected message: {other:?}", self.name),
        }
    }

    fn file(&mut self, document: Uuid) -> &mut File {
        self.files
            .iter_mut()
            .find(|file| file.id == document)
            .unwrap()
    }

    async fn take_all(&mut self, live: &mut Live) {
        while let Ok(message) = timeout(Duration::from_millis(1), live.receive()).await {
            self.receive(message.unwrap().expect("the connection is open"));
        }
    }

    async fn work(&mut self, server: &str, steps: usize) -> Live {
        let mut live = self.connect(server).await;
        for step in 0..steps {
            if step % 30 == 20 && self.random.below(3) == 0 {
                // The connection stops, and the person continues without it.
                drop(live);
                for _ in 0..15 {
                    self.step();
                }
                live = self.connect(server).await;
            }
            for message in [self.step(), self.cursor()].into_iter().flatten() {
                live.send(&message).await.unwrap();
            }
            self.take_all(&mut live).await;
        }
        while !self.letters.is_empty() {
            if let Some(message) = self.step() {
                live.send(&message).await.unwrap();
            }
        }
        while self.files.iter().any(|file| file.acknowledged < file.sent) {
            let message = next(&mut live).await;
            self.receive(message);
        }
        live
    }
}

impl File {
    fn import(&mut self, data: &[u8]) {
        let remote = self.shared.import(data).unwrap();
        self.editor
            .apply_remote(&remote.changes, Some(remote.suggestions))
            .unwrap();
    }

    fn message(&mut self, data: Vec<u8>) -> Option<ClientMessage> {
        if data.is_empty() {
            return None;
        }
        self.sent += 1;
        Some(ClientMessage::Updates {
            document: self.id,
            id: self.sent,
            data,
        })
    }
}

async fn next(live: &mut Live) -> ServerMessage {
    timeout(ANSWER_TIME, live.receive())
        .await
        .expect("the server answered in time")
        .unwrap()
        .expect("the connection is open")
}

async fn start(pool: &PgPool) -> String {
    let state = AppState::new(pool.clone(), Library::in_memory().unwrap());
    serve(router(state)).await
}

async fn team(pool: &PgPool) -> (Vec<String>, Vec<Uuid>) {
    let organization = create_organization(pool, "Field Press").await.unwrap().id;
    let mut tokens = Vec::new();
    let mut first = None;
    for number in 0..PERSONS {
        let email = format!("person{number}@example.com");
        let user = create_user(pool, &email, "Someone", "correct horse battery")
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, $3)")
            .bind(organization)
            .bind(user.id)
            .bind(Role::Member.as_str())
            .execute(pool)
            .await
            .unwrap();
        tokens.push(sessions::start(pool, user.id, "Laptop").await.unwrap().0);
        first.get_or_insert(user.id);
    }
    let project = create_project(pool, organization, "Field Notes")
        .await
        .unwrap();
    let mut documents = Vec::new();
    for path in ["ink.typ", "paper.typ"] {
        let document = create_document(pool, project.id, first.unwrap(), path)
            .await
            .unwrap();
        documents.push(document.id);
    }
    (tokens, documents)
}

/// Removes each word one time. A word with the word of another person inside is complete again
/// after the inner word goes.
fn without_words(mut text: String, mut words: Vec<String>) -> (String, Vec<String>) {
    loop {
        let before = words.len();
        words.retain(|word| {
            let place = text.find(word.as_str());
            if let Some(at) = place {
                text.replace_range(at..at + word.len(), "");
            }
            place.is_none()
        });
        if words.len() == before {
            return (text, words);
        }
    }
}

fn assert_nothing_is_lost(persons: &[Person], texts: &[String]) {
    for (number, text) in texts.iter().enumerate() {
        let of_file = |words: &BTreeSet<(usize, String)>| -> Vec<String> {
            let words = words.iter().filter(|(file, _)| *file == number);
            words.map(|(_, word)| word.clone()).collect()
        };
        let words = persons.iter().flat_map(|person| of_file(&person.words));
        let (rest, lost) = without_words(text.clone(), words.collect());

        assert_eq!(lost, <[String; 0]>::default());
        assert_eq!(rest, CHAPTER);
        for word in persons.iter().flat_map(|person| of_file(&person.gone)) {
            assert!(!text.contains(&word), "{word} came back");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn twenty_persons_edit_the_same_files_and_no_word_is_lost() {
    let Some(database) = test_database().await else {
        return;
    };
    let (tokens, documents) = team(&database.pool).await;
    let mut persons: Vec<Person> = tokens
        .into_iter()
        .enumerate()
        .map(|(number, token)| Person::new(number, token, &documents))
        .collect();
    let server = start(&database.pool).await;
    let mut live = persons[0].connect(&server).await;
    for number in 0..documents.len() {
        persons[0].file = number;
        let first = vec![Edit::insert(Position::new(0), CHAPTER)];
        let message = persons[0].change(first, None).unwrap();
        persons[0].files[number].editor.break_group();
        live.send(&message).await.unwrap();
        next(&mut live).await;
    }
    drop(live);

    // The second round is on a new server, which reads all from the database. In both rounds,
    // the last persons come later.
    for _ in 0..2 {
        let server = start(&database.pool).await;
        let all_wrote = Arc::new(Barrier::new(PERSONS));
        let mut tasks = Vec::new();
        for (number, mut person) in persons.drain(..).enumerate() {
            let (server, all_wrote) = (server.clone(), Arc::clone(&all_wrote));
            tasks.push(tokio::spawn(async move {
                let steps = if number < PERSONS * 3 / 4 {
                    STEPS
                } else {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    STEPS / 2
                };
                let mut live = person.work(&server, steps).await;
                all_wrote.wait().await;
                for number in 0..person.files.len() {
                    // All changes came without a question, so the answer brings nothing new.
                    let before = person.subscribe(&mut live, number).await;
                    assert_eq!(person.files[number].shared.text(), before);
                }
                person
            }));
        }
        for task in tasks {
            persons.push(task.await.unwrap());
        }
    }

    let server = start(&database.pool).await;
    let mut reader = Person::new(PERSONS, persons[0].token.clone(), &documents);
    reader.connect(&server).await;
    let texts: Vec<String> = reader.files.iter().map(|file| file.shared.text()).collect();
    for person in &persons {
        for (file, last) in person.files.iter().zip(&reader.files) {
            assert_eq!(file.shared.text(), last.shared.text(), "{}", person.name);
            assert_eq!(file.editor.buffer().to_string(), last.shared.text());
            assert_eq!(file.editor.suggestions(), last.shared.suggestions());
        }
    }
    assert_nothing_is_lost(&persons, &texts);
}
