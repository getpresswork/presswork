//! Text from a scan: the recognized text, two misread words, a page for the book, and a text from
//! a different PDF viewer.

use std::path::Path;

use iced::keyboard::Modifiers;
use iced::keyboard::key::Named;

use super::book::{CHAPTER, learn_words, lecture, started_book_with};
use super::{Course, RESULT};
use crate::app::Message;
use crate::app::editor_menu::TextMenuMessage;
use crate::film::{Script, Stage, Target};
use crate::film_scenes::EDITOR;
use crate::screens::scan_of;

const SCAN: &str = "lectures-1861.pdf";
const PASTED: [&str; 2] = ["We have here a good deal", "not belonging to it?"];

/// The words on the page, and the result of the text recognition.
const MISREAD: [(&str, &str); 2] = [("candle", "canclle"), ("lamp.", "1arrip.")];

fn first() -> String {
    lecture("You observe a candle is", "the top of the wick.")
}

fn second() -> String {
    lecture("When the flame runs down", "in the part above.")
}

/// The same text with the lines of the page, as a PDF viewer copies it.
fn short_lines(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.len() + word.len() < 48 => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines.join("\n")
}

pub(super) fn stage() -> Stage {
    let (first, second) = (first(), second());
    let pasted = lecture(PASTED[0], PASTED[1]);
    let page = format!(
        "#set page(width: 300pt, height: 420pt, margin: (x: 30pt, y: 34pt))\n\
         #set text(font: \"Libertinus Serif\", size: 12.5pt)\n\
         #set par(justify: true, first-line-indent: 1.2em, leading: 0.7em, spacing: 0.7em)\n\
         {first}\n\n{second}"
    );
    let mut stage = started_book_with("", &[(SCAN, scan_of(&page, &MISREAD))]);
    learn_words(&mut stage.app, &[&first, &second, &pasted]);
    stage
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let pasted = lecture(PASTED[0], PASTED[1]);
    let copied = TextMenuMessage::Pasted(Some(short_lines(&pasted)));
    let place = |x, y| Target::Window { x, y };
    let tools = [course.words("reader-insert-page"), place(1.0, 0.5)];
    let pasted_lines = [
        place(0.035, 0.5),
        Target::In {
            id: EDITOR,
            x: 1.0,
            y: 1.0,
        },
    ];
    let scan_and_text = [place(0.515, 0.42), place(0.97, 0.93)];
    course
        .starts_in(CHAPTER)
        .says("Click the line in your book where the text goes.")
        .near_files_and_text()
        .clicks(Target::EmptyLine)
        .says("Then click the PDF file of the scan.")
        .clicks(Target::Words(SCAN.to_owned()))
        .far()
        .waits(RESULT)
        .says("Click **{reader-text}**. The words of the page show below it.")
        .near(tools)
        .clicks_tool("reader-text")
        .near(scan_and_text)
        .waits(1000)
        .says("The orange words are doubtful. Click **{reader-text-change}** if the proposal is correct.")
        .clicks_on("reader-text-change")
        .says("If not, write the word from the scan, and push [Enter].")
        .with(Script::selects_all)
        .writes("lamp.")
        .pushes(Named::Enter.into(), Modifiers::empty())
        .says("Click **{reader-insert-page}**. The short lines become paragraphs.")
        .far()
        .clicks_on("reader-insert-page")
        .waits(1000)
        .says("You can also paste text from a different PDF viewer.")
        .reads()
        .with(|script| script.tell(Message::TextMenu(copied)))
        .waits(1000)
        .near(pasted_lines)
        .says("Its lines are short. Click **{editor-join-lines}**.")
        .clicks_on("editor-join-lines")
        .waits(RESULT)
        .says("Click **{pane-preview}**. The page of your book shows both texts.")
        .far()
        .clicks_tool("strip-preview")
        .near_text_and_pages()
        .sees_on_the_pages("You observe a candle is a very different thing from a lamp.")
        .points_at(Target::OnPages("a good deal of wind".to_owned()))
}
