//! The scenes of the main part that show how the text of the book comes together.

use presswork_editor::CompletionEvent;
use presswork_preview::Action as PreviewAction;
use presswork_typst::{INDEX_FILE, INDEX_SOURCE, index_mark};

use crate::app::Message;
use crate::film::{Script, Stage, Target, scenes};
use crate::film_colleague::Errand;
use crate::film_stages::{
    book_stage, book_text, changed_stage, open_source, source_messages, suggested_stage,
    suggestions_for,
};
use crate::i18n::Localizer;
use crate::index_panel::Message as IndexMessage;
use crate::ticket_panel::{DRAFT_INPUT, Message as TicketMessage};

pub(crate) const EDITOR: &str = "editor";
pub(crate) const FIRST_LECTURE: &str = "chapters/1-the-flame.typ";
pub(crate) const DRAWING_PAGE: usize = 23;
/// The preview goes to a page with a small space above it. This way hides the space.
pub(crate) const PAGE_EDGE: f32 = 12.5;
/// The hand of a person who writes fast.
pub(crate) const TYPE: u64 = 45;

const WRITTEN_AFTER: &str = "you will observe a train of fire";
const WRITTEN: &str = " going through the air till it reaches the candle.\n\n";
const COMPLETED: &str = "#pl";
const ENGRAVING: &str = "2)";
const WRITTEN_ON: &str = "\n\nI am obliged to be quick and ready, because, if I allow the vapour \
                          time to cool,";
const WRITTEN_PAGE: usize = 21;
const NEXT_BEFORE: &str = "because, if I allow the vapour time to cool,";
const NEXT: &str = " it becomes condensed into a liquid or solid, or the stream of combustible \
                    matter gets disturbed.";
const COLLEAGUE_BEFORE: &str = "Now,";
const COLLEAGUE_WRITES: &str = " as to the shape or form of the flame.";
const QUOTED_AFTER: &str = "Hooke, when he made his investigations";
const NOTE: &str = "#footnote[Hooke wrote that flame is .]";
const REMARK: &str = "Can we show the whole drawing?";
/// The rest of the lecture is not there yet. The editor needs some lines below
/// the cursor to keep the text at its place.
const NOTES: &str = "

// Still to write:
// - the gold and silver, the ruby and the diamond
// - the shape of the flame below the glass shade
// - the drawing by Hooke, with its three parts
// - the shadow of the flame on the screen
// - the flame that goes down in the small chimney
// - the ball of cotton, and the many flames
// - the game of snapdragon
";
const LECTURES: [&str; 7] = [
    FIRST_LECTURE,
    "chapters/2-brightness.typ",
    "chapters/3-water.typ",
    "chapters/4-hydrogen.typ",
    "chapters/5-the-air.typ",
    "chapters/6-carbon.typ",
    "chapters/platinum.typ",
];
const TERMS: [&str; 34] = [
    "alcohol",
    "battery",
    "camphine",
    "carbon",
    "carbonic acid",
    "chalk",
    "charcoal",
    "combustion",
    "cotton",
    "gas",
    "glass",
    "heat",
    "hydrogen",
    "ice",
    "iron",
    "lamp",
    "lime-water",
    "marble",
    "nitrogen",
    "oil",
    "oxygen",
    "phosphorus",
    "platinum",
    "potassium",
    "respiration",
    "spermaceti",
    "steam",
    "tallow",
    "turpentine",
    "vapour",
    "water",
    "wax",
    "wick",
    "zinc",
];
const ENTRIES: usize = 4;
const MARKED: &str = "played at snapdragon";

scenes! {
    write: write_stage, write_script;
    together: together_stage, together_script;
    suggest: suggest_stage, suggest_script;
    correct: correct_stage, correct_script;
    index: index_stage, index_script;
    cite: || lecture_at(QUOTED_AFTER), cite_script;
    quote: quote_stage, quote_script;
    comment: || lecture_at("this little chimney"), comment_script;
}

/// The first lecture up to a phrase, and the list of the rest.
fn lecture_to(phrase: &str) -> (String, usize) {
    let text = book_text(FIRST_LECTURE);
    let end = text.find(phrase).unwrap() + phrase.len();
    (format!("{}{NOTES}", &text[..end]), end)
}

pub(crate) fn lecture_at(phrase: &str) -> Stage {
    let text = book_text(FIRST_LECTURE);
    let cursor = text.find(phrase).unwrap() + phrase.len();
    book_stage(FIRST_LECTURE, &text, cursor)
}

pub(crate) fn go_to(page: usize) -> Message {
    Message::Preview(PreviewAction::GoToPage(page - 1))
}

pub(crate) fn words(id: &str) -> Target {
    Target::Words(Localizer::english().text(id))
}

pub(crate) fn window(x: f32, y: f32) -> Target {
    Target::Window {
        x: x / 1200.0,
        y: y / 592.0,
    }
}

fn write_stage() -> Stage {
    let (text, cursor) = lecture_to(WRITTEN_AFTER);
    book_stage(FIRST_LECTURE, &text, cursor)
}

fn write_script() -> Script {
    Script::default()
        .tell(Message::Preview(PreviewAction::ProblemMarks))
        .tell(go_to(WRITTEN_PAGE))
        .moves(Target::Id(EDITOR), 0)
        .scrolls(395.0, 100)
        .leaves()
        .focus(EDITOR)
        .films()
        .wait(300)
        .types(WRITTEN, TYPE)
        .types(COMPLETED, 90)
        .wait(350)
        .tell(Message::Complete(CompletionEvent::Accept))
        .wait(40)
        .types("(", 40)
        .types(ENGRAVING, 40)
        .at(4300)
        .types(WRITTEN_ON, 22)
}

fn together_stage() -> Stage {
    let (text, cursor) = lecture_to(NEXT_BEFORE);
    let both = format!("{NEXT_BEFORE}\n\n{COLLEAGUE_BEFORE}");
    let text = text.replacen(NEXT_BEFORE, &both, 1);
    book_stage(FIRST_LECTURE, &text, cursor)
}

fn together_script() -> Script {
    Script::default()
        .tell(Message::Preview(PreviewAction::ProblemMarks))
        .tell(go_to(WRITTEN_PAGE))
        .moves(Target::Id(EDITOR), 0)
        .scrolls(395.0, 100)
        .leaves()
        .focus(EDITOR)
        .colleague_stands_after("cool,\n\nNow,")
        .films()
        .wait(950)
        .types(NEXT, 38)
        .at(1100)
        .colleague_types(COLLEAGUE_WRITES, 95)
}

fn suggest_stage() -> Stage {
    let (text, place, suggestions) =
        suggestions_for(&book_text(FIRST_LECTURE), "common-place", "simple");
    suggested_stage(FIRST_LECTURE, &text, place, &suggestions)
}

fn suggest_script() -> Script {
    Script::default()
        .tell(go_to(21))
        .scrolls(PAGE_EDGE, 100)
        .moves(Target::Id(EDITOR), 0)
        .scrolls(200.0, 100)
        .leaves()
        .focus(EDITOR)
        .films()
        .wait(950)
        .tell(Message::Complete(CompletionEvent::Correct))
        .wait(900)
        .holds_pages()
        .tell(Message::Complete(CompletionEvent::Accept))
        .at(3300)
        .shows_pages()
}

/// The book has the correct word.
fn wrong_word_at(phrase: &str) -> Stage {
    let text = book_text(FIRST_LECTURE).replacen("sketched many years", "sketched many yers", 1);
    book_stage(FIRST_LECTURE, &text, text.find(phrase).unwrap() + 2)
}

fn correct_stage() -> Stage {
    wrong_word_at("see, and which, if")
}

pub(crate) fn wrong_word_stage() -> Stage {
    wrong_word_at("yers ago")
}

fn correct_script() -> Script {
    Script::default()
        .moves(window(960.0, 420.0), 0)
        .tell(go_to(DRAWING_PAGE))
        .scrolls(PAGE_EDGE, 100)
        .films()
        .wait(200)
        .moves(window(1018.0, 291.0), 750)
        .click()
        .wait(300)
        .leaves()
        .holds_pages()
        .at(2500)
        .types("a", TYPE)
        .at(4100)
        .shows_pages()
}

/// The first paragraph of a lecture that has a term gets the mark for it. No term
/// has more marks than one line of the index has space for.
fn marked(file: &str, marks: &mut [usize; TERMS.len()]) -> String {
    let mut text = book_text(file);
    for (term, count) in TERMS.iter().zip(marks) {
        if *count == ENTRIES {
            continue;
        }
        let start = |line: &str| line.starts_with(char::is_alphabetic);
        let mut place = 0;
        for line in text.split_inclusive('\n') {
            let words = format!(" {term} ");
            if let Some(at) = line.find(&words).filter(|_| start(line)) {
                place += at + words.len() - 1;
                let mark = index_mark(&[term], &text[place..]);
                text.insert_str(place, &mark);
                *count += 1;
                break;
            }
            place += line.len();
        }
    }
    format!("#import \"../{INDEX_FILE}\": index\n{text}")
}

fn index_stage() -> Stage {
    let mut marks = [0; TERMS.len()];
    let mut texts: Vec<_> = LECTURES
        .iter()
        .map(|file| (*file, marked(file, &mut marks)))
        .collect();
    let main = book_text("main.typ");
    texts.push((
        "main.typ",
        format!("#import \"{INDEX_FILE}\": print-index\n{main}#print-index()\n"),
    ));
    texts.push((INDEX_FILE, INDEX_SOURCE.to_owned()));
    let cursor = texts[0].1.find(MARKED).unwrap() + MARKED.len() - 3;
    changed_stage(&texts, cursor, &[])
}

fn index_script() -> Script {
    Script::default()
        .tell(Message::Index(IndexMessage::Toggle))
        .moves(Target::Id(EDITOR), 0)
        .scrolls(200.0, 100)
        .moves(window(430.0, 420.0), 0)
        .tell(go_to(159))
        .films()
        .wait(200)
        .moves(Target::Id("index-mark"), 800)
        .holds_pages()
        .click()
        .wait(400)
        .leaves()
        .at(3000)
        .shows_pages()
}

fn cite_script() -> Script {
    Script::default()
        .tell(go_to(158))
        .moves(Target::Id(EDITOR), 0)
        .scrolls(200.0, 100)
        .leaves()
        .focus(EDITOR)
        .films()
        .wait(950)
        .types(" @mic", 110)
        .wait(600)
        .holds_pages()
        .tell(Message::Complete(CompletionEvent::Accept))
        .at(3600)
        .shows_pages()
}

fn quote_stage() -> Stage {
    let note = format!("{QUOTED_AFTER}{NOTE}");
    let text = book_text(FIRST_LECTURE).replacen(QUOTED_AFTER, &note, 1);
    let cursor = text.find(&note).unwrap() + note.len() - 2;
    let mut stage = book_stage(FIRST_LECTURE, &text, cursor);
    open_source(&mut stage.app);
    stage
}

fn quote_script() -> Script {
    let before = Script::default()
        .moves(Target::Id(EDITOR), 0)
        .scrolls(150.0, 100)
        .moves(window(950.0, 300.0), 0)
        .tell(go_to(DRAWING_PAGE))
        .scrolls(130.0, 100)
        .wait(100);
    source_messages()
        .into_iter()
        .fold(before, Script::tell)
        .moves(window(985.0, 400.0), 0)
        .films()
        .wait(150)
        .moves(window(924.0, 356.0), 700)
        .press()
        .moves(window(835.0, 386.0), 1200)
        .release()
        .wait(250)
        .moves(words("reader-cite-quotation"), 1000)
        .wait(150)
        .click()
        .wait(500)
        .leaves()
}

fn comment_script() -> Script {
    Script::default()
        .moves(window(985.0, 400.0), 0)
        .tell(go_to(DRAWING_PAGE))
        .scrolls(PAGE_EDGE, 100)
        .tell(Message::Preview(PreviewAction::Comments))
        .tell(Message::Tickets(TicketMessage::Loaded(Ok(Vec::new()))))
        .films()
        .wait(200)
        .moves(window(890.0, 291.0), 700)
        .click()
        .wait(1400)
        .focus(DRAFT_INPUT)
        .types(REMARK, 50)
        .moves(words("tickets-send"), 700)
        .click()
        .colleague_does(Errand::Comment {
            after: "I have a ",
            words: "drawing",
            texts: &[REMARK],
        })
        .wait(400)
        .leaves()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_typed_words_stand_in_the_chapter() {
        let text = book_text(FIRST_LECTURE);
        let typed = format!("{WRITTEN_AFTER}{WRITTEN}#plate({ENGRAVING}{WRITTEN_ON}");
        let next = format!("{NEXT_BEFORE}{NEXT}\n\n{COLLEAGUE_BEFORE}{COLLEAGUE_WRITES}");

        assert!(text.contains(&typed));
        assert!(text.contains(&next));
    }
}
