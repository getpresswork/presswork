use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::ops::Range;
use std::sync::Arc;

use iced::alignment::Vertical;
use iced::widget::text_editor::{self, Content};
use iced::widget::{button, column, container, image, row, space, tooltip};
use iced::{Element, Fill, Font, Task};
use presswork_typst::{DocExample, MATH_FAMILY, equation, equation_at, is_code, is_math};
use presswork_ui::control::WithKeys as _;
use presswork_ui::footer::with_footer;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::widget::{checkbox, dialog_button, scrollable};
use presswork_ui::{font, font_size, line_height, space as gap};

use crate::chrome;
use crate::examples::{Examples, Rendered};
use crate::i18n::Localizer;
use crate::right_click;

const DIALOG_WIDTH: f32 = 620.0;
const FIELD_HEIGHT: f32 = 72.0;
const PALETTE_HEIGHT: f32 = 132.0;
const PREVIEW_HEIGHT: f32 = 130.0;
const SYMBOL_WIDTH: f32 = 40.0;
const PREAMBLE: &str = "#set page(width: auto, margin: 10pt)\n#set text(size: 14pt)\n";
const MATH: Font = Font::with_name(MATH_FAMILY);

type Symbol = (&'static str, &'static str);

const GROUPS: [(&str, &[Symbol]); 6] = [
    (
        "math-structures",
        &[
            ("a/b", "frac(a, b)"),
            ("√x", "sqrt(x)"),
            ("ⁿ√x", "root(n, x)"),
            ("xⁿ", "x^n"),
            ("xₙ", "x_n"),
            ("∑ₙ", "sum_(i = 1)^n"),
            ("∏ₙ", "product_(i = 1)^n"),
            ("∫ₐ", "integral_a^b"),
            ("lim", "lim_(x -> oo)"),
            ("(aᵢ)", "mat(a, b; c, d)"),
            ("(a)", "vec(a, b)"),
            ("{", "cases(a \"if\" x > 0, b \"else\")"),
            ("|x|", "abs(x)"),
            ("‖x‖", "norm(x)"),
        ],
    ),
    (
        "math-greek",
        &[
            ("α", "alpha"),
            ("β", "beta"),
            ("γ", "gamma"),
            ("δ", "delta"),
            ("ε", "epsilon"),
            ("ζ", "zeta"),
            ("η", "eta"),
            ("θ", "theta"),
            ("κ", "kappa"),
            ("λ", "lambda"),
            ("μ", "mu"),
            ("ν", "nu"),
            ("ξ", "xi"),
            ("π", "pi"),
            ("ρ", "rho"),
            ("σ", "sigma"),
            ("τ", "tau"),
            ("φ", "phi"),
            ("χ", "chi"),
            ("ψ", "psi"),
            ("ω", "omega"),
            ("Γ", "Gamma"),
            ("Δ", "Delta"),
            ("Θ", "Theta"),
            ("Λ", "Lambda"),
            ("Ξ", "Xi"),
            ("Π", "Pi"),
            ("Σ", "Sigma"),
            ("Φ", "Phi"),
            ("Ψ", "Psi"),
            ("Ω", "Omega"),
        ],
    ),
    (
        "math-operators",
        &[
            ("±", "plus.minus"),
            ("×", "times"),
            ("÷", "div"),
            ("⋅", "dot.op"),
            ("∑", "sum"),
            ("∏", "product"),
            ("∫", "integral"),
            ("∮", "integral.cont"),
            ("∂", "partial"),
            ("∇", "nabla"),
            ("∞", "oo"),
        ],
    ),
    (
        "math-relations",
        &[
            ("≠", "eq.not"),
            ("≤", "lt.eq"),
            ("≥", "gt.eq"),
            ("≪", "lt.double"),
            ("≫", "gt.double"),
            ("≈", "approx"),
            ("≡", "equiv"),
            ("∼", "tilde.op"),
            ("∝", "prop"),
        ],
    ),
    (
        "math-arrows",
        &[
            ("→", "arrow.r"),
            ("←", "arrow.l"),
            ("↔", "arrow.l.r"),
            ("⇒", "arrow.r.double"),
            ("⇔", "arrow.l.r.double"),
            ("↦", "arrow.r.bar"),
            ("↑", "arrow.t"),
            ("↓", "arrow.b"),
        ],
    ),
    (
        "math-sets",
        &[
            ("∈", "in"),
            ("∉", "in.not"),
            ("⊂", "subset"),
            ("⊆", "subset.eq"),
            ("⊃", "supset"),
            ("∪", "union"),
            ("∩", "inter"),
            ("∅", "emptyset"),
            ("∀", "forall"),
            ("∃", "exists"),
            ("¬", "not"),
            ("∧", "and"),
            ("∨", "or"),
            ("ℕ", "NN"),
            ("ℤ", "ZZ"),
            ("ℚ", "QQ"),
            ("ℝ", "RR"),
            ("ℂ", "CC"),
        ],
    ),
];

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 9] = [
    "math-title-new",
    "math-title-edit",
    "math-hint",
    "math-block",
    "math-no-preview",
    "math-cancel",
    "math-insert",
    "math-save",
    "math-changed",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Edit(text_editor::Action),
    Group(usize),
    Insert(&'static str),
    Block(bool),
    Rendered(Rendered),
    Save,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Same,
    Replace(Range<usize>, String),
    Changed,
}

#[derive(Debug)]
pub(crate) struct MathBuilder {
    content: Content,
    block: bool,
    original: Option<String>,
    group: usize,
    examples: Examples,
    shown: Option<u128>,
    failed: bool,
    changed: bool,
}

impl MathBuilder {
    pub(crate) fn open(source: &str, cursor: usize) -> (Self, Task<Message>) {
        let found = equation_at(source, cursor);
        let mut builder = Self {
            content: Content::with_text(found.as_ref().map_or("", |found| &found.math)),
            block: found.as_ref().is_some_and(|found| found.block),
            original: found.map(|found| source[found.range].to_owned()),
            group: 0,
            examples: Examples::default(),
            shown: None,
            failed: false,
            changed: false,
        };
        let task = builder.render();
        (builder, task)
    }

    pub(crate) fn math(&self) -> String {
        self.content.text().trim().to_owned()
    }

    fn example(&self) -> Option<DocExample> {
        let math = self.math();
        if !is_math(&math) {
            return None;
        }
        let source = format!("{PREAMBLE}{}", equation(&math, true));
        let mut hasher = DefaultHasher::new();
        source.hash(&mut hasher);
        Some(DocExample {
            id: hasher.finish().into(),
            source,
        })
    }

    fn render(&mut self) -> Task<Message> {
        let Some(example) = self.example() else {
            return Task::none();
        };
        if self.examples.pages(example.id).is_some() {
            self.shown = Some(example.id);
            self.failed = false;
        }
        self.examples.render(&[example]).map(Message::Rendered)
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Edit(action) => {
                let is_edit = action.is_edit();
                self.content.perform(action);
                if is_edit {
                    return self.render();
                }
            }
            Message::Group(group) => self.group = group,
            Message::Insert(snippet) => {
                let snippet = self.spaced(snippet);
                self.content
                    .perform(text_editor::Action::Edit(text_editor::Edit::Paste(
                        Arc::new(snippet),
                    )));
                return self.render();
            }
            Message::Block(block) => self.block = block,
            Message::Rendered(rendered) => {
                let id = rendered.id;
                let current = self.example();
                self.examples.rendered(rendered, current.as_slice());
                if current.is_some_and(|example| example.id == id) {
                    self.failed = self.examples.pages(id).is_none();
                    if !self.failed {
                        self.shown = Some(id);
                    }
                }
            }
            Message::Save | Message::Cancel => {}
        }
        Task::none()
    }

    #[cfg(test)]
    pub(crate) fn draw_now(&mut self) {
        if let Some(example) = self.example() {
            self.examples.render_now(std::slice::from_ref(&example));
            self.shown = Some(example.id);
        }
    }

    fn spaced(&self, snippet: &str) -> String {
        let cursor = self.content.cursor().position;
        let needs_space = self.content.line(cursor.line).is_some_and(|line| {
            line.text
                .get(..cursor.column)
                .and_then(|before| before.chars().next_back())
                .is_some_and(|last| !last.is_whitespace() && last != '(')
        });
        let space = if needs_space { " " } else { "" };
        format!("{space}{snippet} ")
    }

    pub(crate) fn outcome(&mut self, source: &str, cursor: usize) -> Outcome {
        let written = equation(&self.math(), self.block);
        let Some(original) = &self.original else {
            let glued = !is_code(source, cursor)
                && source[..cursor]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric);
            let space = if glued { " " } else { "" };
            return Outcome::Replace(cursor..cursor, format!("{space}{written}"));
        };
        if *original == written {
            return Outcome::Same;
        }
        match equation_at(source, cursor) {
            Some(found) if source[found.range.clone()] == *original => {
                Outcome::Replace(found.range, written)
            }
            _ => {
                self.changed = true;
                Outcome::Changed
            }
        }
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let (title, save) = if self.original.is_some() {
            ("math-title-edit", "math-save")
        } else {
            ("math-title-new", "math-insert")
        };
        let correct = is_math(&self.math());
        let field = right_click::text_area(
            iced::widget::text_editor(&self.content)
                .on_action(Message::Edit)
                .font(font::MONO)
                .height(FIELD_HEIGHT)
                .padding(gap::S)
                .style(style::area_or_error(correct || self.content.is_empty())),
            &self.content,
        );
        let buttons = row![
            checkbox(self.block)
                .label(localizer.text("math-block"))
                .text_size(font_size::SMALL)
                .on_toggle(Message::Block)
                .with_keys(),
            space::horizontal(),
            dialog_button(localizer.text("math-cancel"), style::secondary)
                .on_press(Message::Cancel)
                .with_keys(),
            dialog_button(localizer.text(save), style::primary)
                .on_press_maybe(correct.then_some(Message::Save))
                .with_keys(),
        ]
        .align_y(Vertical::Center)
        .spacing(gap::S);
        let body = column![
            text(localizer.text(title))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            text(localizer.text("math-hint"))
                .size(font_size::SMALL)
                .style(style::muted),
            field,
            self.palette(localizer),
            self.preview(localizer),
        ]
        .spacing(gap::M);
        let mut footer = column![].spacing(gap::M);
        if self.changed {
            footer = footer.push(
                text(localizer.text("math-changed"))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        let card = container(with_footer(body, footer.push(buttons)))
            .padding(gap::L)
            .width(DIALOG_WIDTH)
            .style(style::popup);
        presswork_ui::widget::dialog(card)
    }

    fn palette(&self, localizer: &Localizer) -> Element<'_, Message> {
        let groups = row(GROUPS.iter().enumerate().map(|(index, (name, _))| {
            button(text(localizer.text(name)).size(font_size::SMALL))
                .padding([gap::XS, gap::S])
                .style(style::tab(index == self.group))
                .on_press(Message::Group(index))
                .with_keys()
        }))
        .spacing(gap::XXS);
        let symbols = row(GROUPS[self.group].1.iter().map(|(label, snippet)| {
            chrome::tip(
                button(text(*label).font(MATH).center().width(SYMBOL_WIDTH))
                    .padding(gap::XS)
                    .style(style::ghost)
                    .on_press(Message::Insert(snippet))
                    .with_keys(),
                (*snippet).to_owned(),
                tooltip::Position::Top,
            )
        }))
        .spacing(gap::XXS)
        .wrap();
        column![
            groups,
            container(scrollable(symbols)).height(PALETTE_HEIGHT)
        ]
        .spacing(gap::S)
        .into()
    }

    fn preview(&self, localizer: &Localizer) -> Element<'_, Message> {
        let content: Element<'_, Message> = if self.failed {
            text(localizer.text("math-no-preview"))
                .size(font_size::SMALL)
                .style(style::muted)
                .into()
        } else {
            let pages = self
                .shown
                .and_then(|id| self.examples.pages(id))
                .unwrap_or_default();
            column(
                pages
                    .iter()
                    .map(|page| image(page.handle.clone()).width(page.width).into()),
            )
            .into()
        };
        container(content)
            .center(Fill)
            .height(PREVIEW_HEIGHT)
            .clip(true)
            .style(style::card)
            .into()
    }
}
#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_typst::render_example;

    use super::*;
    use crate::chrome::fits_smallest_window;

    const TEXT: &str = "Text $x^2$ and more";

    fn builder(source: &str, cursor: usize) -> MathBuilder {
        MathBuilder::open(source, cursor).0
    }

    fn shows(builder: &MathBuilder, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(builder.view(&localizer)).find(words).is_ok()
    }

    fn draw(math: &str) -> Option<Vec<presswork_typst::PageImage>> {
        render_example(&format!("{PREAMBLE}$ {math} $"), 1.0)
    }

    #[test]
    fn each_text_of_the_math_builder_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS.into_iter().chain(GROUPS.map(|group| group.0)) {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn each_symbol_looks_as_its_name_in_typst() {
        let different: Vec<&Symbol> = GROUPS[1..]
            .iter()
            .flat_map(|(_, symbols)| *symbols)
            .filter(|(label, name)| draw(name).is_none() || draw(label) != draw(name))
            .collect();

        assert!(different.is_empty(), "{different:?}");
    }

    #[test]
    fn each_structure_compiles() {
        for (_, snippet) in GROUPS[0].1 {
            assert!(draw(snippet).is_some(), "{snippet}");
        }
    }

    #[test]
    fn a_symbol_goes_to_the_cursor_with_spaces() {
        let mut builder = builder("", 0);

        for snippet in ["alpha", "plus.minus", "beta"] {
            let _ = builder.update(Message::Insert(snippet));
        }

        assert_eq!(builder.math(), "alpha plus.minus beta");
        assert_eq!(
            builder.outcome("", 0),
            Outcome::Replace(0..0, "$alpha plus.minus beta$".to_owned())
        );
    }

    #[test]
    fn a_new_equation_does_not_stick_to_a_word() {
        let mut builder = builder(TEXT, 4);
        let _ = builder.update(Message::Insert("pi"));

        assert!(shows(&builder, "Insert an equation"));
        assert_eq!(
            builder.outcome(TEXT, 4),
            Outcome::Replace(4..4, " $pi$".to_owned())
        );
    }

    #[test]
    fn the_equation_at_the_cursor_opens_and_goes_back_to_its_place() {
        let mut builder = builder(TEXT, 7);

        assert!(shows(&builder, "Edit the equation"));
        assert_eq!(builder.math(), "x^2");
        assert_eq!(builder.outcome(TEXT, 7), Outcome::Same);
        let _ = builder.update(Message::Block(true));
        assert_eq!(
            builder.outcome(TEXT, 7),
            Outcome::Replace(5..10, "$ x^2 $".to_owned())
        );
        assert_eq!(builder.outcome("Text $y$ and more", 7), Outcome::Changed);
    }

    #[test]
    fn the_preview_shows_the_equation_and_tells_when_it_cannot() {
        let mut builder = builder(TEXT, 7);
        let example = builder.example().unwrap();
        builder.examples.render_now(std::slice::from_ref(&example));

        let _ = builder.render();
        assert_eq!(builder.shown, Some(example.id));
        builder.failed = true;

        assert!(shows(
            &builder,
            "Presswork cannot show this equation. It can contain a name that is only in your document."
        ));
    }

    #[test]
    fn an_empty_equation_cannot_be_inserted() {
        let builder = builder("", 0);
        let localizer = Localizer::english();
        let mut ui = simulator(builder.view(&localizer));

        ui.click("Insert").unwrap();

        assert_eq!(ui.into_messages().count(), 0);
    }

    #[test]
    fn the_smallest_window_shows_the_buttons() {
        let localizer = Localizer::english();
        let builder = builder(TEXT, 6);

        for words in ["Cancel", "Save"] {
            assert!(
                fits_smallest_window(builder.view(&localizer), words),
                "{words}"
            );
        }
    }
}
