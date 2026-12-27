use std::cmp::Reverse;
use std::ops::Range;
use std::sync::Arc;

use presswork_project::TypesetSettings;
use typst::World as _;
use typst::syntax::{FileId, LinkedNode, Source, SyntaxKind, ast};
use typst_layout::PagedDocument;

use crate::compile::compile_trial;
use crate::ide::{Analysis, project_path};
use crate::job::Output;
use crate::outline::SourceRange;
use crate::page_print::{changed_pages, page_prints};
use crate::preflight::{Problem, ProblemKind};
use crate::program::Stop;
use crate::quality::{HYPHENS, Line, faults, paragraphs};

/// Changes of the letterspacing, in parts of 10,000 of the type size.
const CHANGES: [i32; 8] = [-25, 25, -50, 50, -75, 75, -100, 100];
const MOST_REPAIRS: usize = 3;
const EM: f64 = 10_000.0;
/// Elements that are not a part of the paragraph next to them.
const BLOCKS: [&str; 14] = [
    "align",
    "bibliography",
    "block",
    "colbreak",
    "columns",
    "figure",
    "grid",
    "image",
    "outline",
    "pagebreak",
    "place",
    "stack",
    "table",
    "v",
];

/// A new text for the source of one paragraph that corrects its lines.
#[derive(Debug, Clone)]
pub struct Repair {
    /// The change of the letterspacing, in parts of 10,000 of the type size.
    pub change: i32,
    /// The paragraph, and its text before the repair.
    pub source: SourceRange,
    pub before: String,
    /// The changes at the start and at the end of the paragraph. The text
    /// between them stays as it is.
    pub edits: [(Range<usize>, String); 2],
    /// The pages that look different with the new text.
    pub pages: Vec<usize>,
    pub output: Arc<Output>,
}

#[derive(Debug, Clone)]
pub struct Trial {
    pub number: usize,
    pub count: usize,
    pub repair: Option<Repair>,
}

impl ProblemKind {
    /// If a different letterspacing of the paragraph can correct the problem.
    #[must_use]
    pub fn is_repairable(&self) -> bool {
        matches!(
            self,
            Self::Widow
                | Self::Orphan
                | Self::StackedHyphens { .. }
                | Self::ShortLastLine { .. }
                | Self::LooseLine { .. }
        )
    }
}

impl Analysis {
    /// Typesets the document again with small changes of the letterspacing of
    /// the paragraph of the problem, and gives the result of each trial to
    /// `report`. A repair corrects all the problems of the paragraph and causes
    /// no problem in a different paragraph.
    pub fn repair(
        &self,
        problem: &Problem,
        settings: &TypesetSettings,
        stop: &Stop,
        mut report: impl FnMut(Trial),
    ) {
        let Some(bench) = Bench::new(self, problem, settings) else {
            return;
        };
        stop.run(|| bench.run(&mut report));
    }
}

/// Puts the repairs that change only a few pages first, and then the smallest
/// changes of the letterspacing. Removes those that are too many.
pub fn sort_repairs(repairs: &mut Vec<Repair>) {
    repairs.sort_by_key(|repair| (repair.pages.len(), repair.change.abs()));
    repairs.truncate(MOST_REPAIRS);
}

struct Bench<'a> {
    analysis: &'a Analysis,
    document: &'a PagedDocument,
    settings: &'a TypesetSettings,
    paragraphs: Vec<Vec<Line>>,
    index: usize,
    prints: Vec<u128>,
    file: FileId,
    source: Source,
    place: Place,
}

/// The source of a paragraph. If a repair already changed its letterspacing,
/// `text` is the part in the brackets of this repair.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Place {
    all: Range<usize>,
    text: Range<usize>,
}

impl Place {
    fn edits(&self, letterspacing: Option<i32>) -> [(Range<usize>, String); 2] {
        let (start, end) = letterspacing.map_or_else(Default::default, |letterspacing| {
            let value = f64::from(letterspacing) / EM;
            (format!("#text(tracking: {value}em)["), "]".to_owned())
        });
        [
            (self.all.start..self.text.start, start),
            (self.text.end..self.all.end, end),
        ]
    }
}

impl<'a> Bench<'a> {
    fn new(
        analysis: &'a Analysis,
        problem: &Problem,
        settings: &'a TypesetSettings,
    ) -> Option<Self> {
        let document = analysis.document()?;
        let paragraphs = paragraphs(document);
        let index = paragraphs.iter().position(|lines| {
            faults(lines, settings).iter().any(|fault| {
                Some(fault.page) == problem.page
                    && Some(fault.area) == problem.area
                    && fault.kind == problem.kind
            })
        })?;
        let file = paragraphs[index].iter().find_map(|line| line.span.id())?;
        let source = analysis.world().source(file).ok()?;
        let place = place_of(&source, &paragraphs[index])?;
        Some(Self {
            analysis,
            document,
            settings,
            index,
            prints: page_prints(document),
            file,
            source,
            place,
            paragraphs,
        })
    }

    fn run(&self, report: &mut impl FnMut(Trial)) {
        let mut normal = letterspacing(&self.paragraphs[self.index]);
        let mut trials: Vec<i32> = CHANGES.to_vec();
        if self.place.text != self.place.all {
            trials.insert(0, 0);
        }
        let mut seen = vec![breaks(&self.paragraphs[self.index])];
        let mut found = 0;
        for (index, change) in trials.iter().enumerate() {
            let edits = self.place.edits((*change != 0).then_some(normal + change));
            let output = self.compile(&edits);
            if *change == 0 {
                normal = output
                    .as_ref()
                    .and_then(|output| output.analysis.as_ref()?.document())
                    .and_then(|document| {
                        paragraphs(document)
                            .get(self.index)
                            .map(|lines| letterspacing(lines))
                    })
                    .unwrap_or_default();
            }
            let repair = output.and_then(|output| self.judge(output, *change, edits, &mut seen));
            if let Some(repair) = &repair
                && self.stays_on_its_pages(repair)
            {
                found += 1;
            }
            report(Trial {
                number: index + 1,
                count: trials.len(),
                repair,
            });
            if found == MOST_REPAIRS {
                return;
            }
        }
    }

    fn compile(&self, [start, end]: &[(Range<usize>, String); 2]) -> Option<Output> {
        let mut source = self.source.clone();
        source.edit(end.0.clone(), &end.1);
        source.edit(start.0.clone(), &start.1);
        let mut world = self.analysis.world().clone();
        world.set_source(source);
        let compilation = compile_trial(&world, self.document);
        if !compilation.settled {
            return None;
        }
        let document = compilation.document?;
        let continued = compilation.layouts.is_some();
        Some(Output {
            pages: None,
            diagnostics: compilation.diagnostics,
            duration: compilation.duration,
            analysis: Some(Analysis::new(world, Some(document)).continued(continued)),
        })
    }

    fn judge(
        &self,
        output: Output,
        change: i32,
        edits: [(Range<usize>, String); 2],
        seen: &mut Vec<Vec<String>>,
    ) -> Option<Repair> {
        let document = output.analysis.as_ref()?.document()?;
        let paragraphs = paragraphs(document);
        let lines = paragraphs.get(self.index)?;
        let breaks = breaks(lines);
        if paragraphs.len() != self.paragraphs.len()
            || seen.contains(&breaks)
            || words(lines) != words(&self.paragraphs[self.index])
        {
            return None;
        }
        seen.push(breaks);
        if !faults(lines, self.settings).is_empty() || self.causes_a_problem(&paragraphs) {
            return None;
        }
        let pages = changed_pages(&self.prints, &page_prints(document));
        Some(Repair {
            change,
            source: self.source_range()?,
            before: self.source.text()[self.place.all.clone()].to_owned(),
            edits,
            pages,
            output: Arc::new(output),
        })
    }

    fn causes_a_problem(&self, after: &[Vec<Line>]) -> bool {
        self.paragraphs.iter().zip(after).any(|(old, new)| {
            old != new && faults(new, self.settings).len() > faults(old, self.settings).len()
        })
    }

    fn stays_on_its_pages(&self, repair: &Repair) -> bool {
        let lines = &self.paragraphs[self.index];
        repair
            .pages
            .iter()
            .all(|page| lines.iter().any(|line| line.page == *page))
    }

    fn source_range(&self) -> Option<SourceRange> {
        let range = self.place.all.clone();
        if self.file == self.analysis.world().main() {
            return Some(SourceRange::Main(range));
        }
        Some(SourceRange::File(project_path(self.file)?, range))
    }
}

fn breaks(lines: &[Line]) -> Vec<String> {
    lines.iter().map(|line| line.text.clone()).collect()
}

/// The letters of the paragraph, which do not depend on the line breaks.
fn words(lines: &[Line]) -> String {
    lines
        .iter()
        .flat_map(|line| line.text.chars())
        .filter(|character| !character.is_whitespace() && !HYPHENS.contains(character))
        .collect()
}

/// The last line usually has no extra space between its letters, because Typst
/// does not justify it.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a letterspacing is a small number"
)]
fn letterspacing(lines: &[Line]) -> i32 {
    lines
        .last()
        .map_or(0, |line| (line.letterspacing * EM).round() as i32)
}

/// Finds the source of a paragraph from the first letters of its lines. A line
/// can start with text from a different place, such as the text of a variable,
/// so the place that has the most lines is the correct one.
fn place_of(source: &Source, lines: &[Line]) -> Option<Place> {
    let mut places: Vec<(Place, usize)> = Vec::new();
    for node in lines.iter().filter_map(|line| source.find(line.span)) {
        for place in places_around(&node) {
            match places.iter_mut().find(|(known, _)| known.all == place.all) {
                Some((_, count)) => *count += 1,
                None => places.push((place, 1)),
            }
        }
    }
    places
        .into_iter()
        .max_by_key(|(place, count)| (*count, Reverse(place.all.len())))
        .map(|(place, _)| place)
}

fn places_around(node: &LinkedNode<'_>) -> Vec<Place> {
    let mut places = Vec::new();
    let mut child = node.clone();
    while let Some(parent) = child.parent().cloned() {
        if parent.kind() == SyntaxKind::Markup
            && holds_paragraphs(&parent)
            && let Some(text) = run_around(&parent, child.index())
        {
            let all = repaired(&parent, &text).unwrap_or_else(|| text.clone());
            places.push(Place { all, text });
        }
        child = parent;
    }
    places
}

fn holds_paragraphs(markup: &LinkedNode<'_>) -> bool {
    markup.parent_kind().is_none_or(|kind| {
        matches!(
            kind,
            SyntaxKind::ContentBlock
                | SyntaxKind::ListItem
                | SyntaxKind::EnumItem
                | SyntaxKind::TermItem
        )
    })
}

/// The part of the markup from the end of the block before the child to the
/// start of the block after it.
fn run_around(markup: &LinkedNode<'_>, child: usize) -> Option<Range<usize>> {
    let children: Vec<LinkedNode<'_>> = markup.children().collect();
    let apart = blocks(&children);
    if *apart.get(child)? {
        return None;
    }
    let before = apart[..child].iter().rposition(|apart| *apart);
    let after = apart[child..].iter().position(|apart| *apart);
    let run = &children
        [before.map_or(0, |index| index + 1)..after.map_or(children.len(), |index| child + index)];
    let shows = |node: &&LinkedNode<'_>| !is_gap(node);
    let first = run.iter().find(shows)?;
    let last = run.iter().rfind(shows)?;
    Some(first.offset()..last.range().end)
}

fn is_gap(node: &LinkedNode<'_>) -> bool {
    matches!(
        node.kind(),
        SyntaxKind::Space | SyntaxKind::LineComment | SyntaxKind::BlockComment
    )
}

fn blocks(children: &[LinkedNode<'_>]) -> Vec<bool> {
    let mut apart: Vec<bool> = Vec::with_capacity(children.len());
    for (index, node) in children.iter().enumerate() {
        let follows_block = children[..index]
            .iter()
            .rposition(|node| !is_gap(node))
            .is_some_and(|before| apart[before]);
        let is_apart = match node.kind() {
            SyntaxKind::Hash => children.get(index + 1).is_some_and(is_block_code),
            SyntaxKind::Label | SyntaxKind::Semicolon => follows_block,
            SyntaxKind::Parbreak
            | SyntaxKind::Heading
            | SyntaxKind::ListItem
            | SyntaxKind::EnumItem
            | SyntaxKind::TermItem => true,
            SyntaxKind::Equation => node
                .cast::<ast::Equation<'_>>()
                .is_some_and(ast::Equation::block),
            SyntaxKind::Raw => node.cast::<ast::Raw<'_>>().is_some_and(ast::Raw::block),
            _ => is_block_code(node),
        };
        apart.push(is_apart);
    }
    apart
}

fn is_block_code(node: &LinkedNode<'_>) -> bool {
    match node.kind() {
        SyntaxKind::LetBinding
        | SyntaxKind::SetRule
        | SyntaxKind::ShowRule
        | SyntaxKind::ModuleImport
        | SyntaxKind::ModuleInclude => true,
        SyntaxKind::FuncCall => {
            called(node).is_some_and(|function| BLOCKS.contains(&function.as_str()))
        }
        _ => false,
    }
}

fn called(node: &LinkedNode<'_>) -> Option<String> {
    match node.cast::<ast::FuncCall<'_>>()?.callee() {
        ast::Expr::Ident(name) => Some(name.as_str().to_owned()),
        _ => None,
    }
}

/// The range of `#text(tracking: …)[…]` if this is all that is around the text.
fn repaired(markup: &LinkedNode<'_>, text: &Range<usize>) -> Option<Range<usize>> {
    let body = markup.parent()?;
    let call = body.parent()?.parent()?;
    if called(call)? != "text" {
        return None;
    }
    let mut arguments = call.cast::<ast::FuncCall<'_>>()?.args().items();
    let only_letterspacing = matches!(
        (arguments.next(), arguments.next(), arguments.next()),
        (Some(ast::Arg::Named(first)), Some(ast::Arg::Pos(_)), None)
            if first.name().as_str() == "tracking"
    );
    let hash = call
        .prev_sibling()
        .filter(|node| node.kind() == SyntaxKind::Hash)?;
    let is_all = markup
        .children()
        .filter(|node| !is_gap(node))
        .all(|node| text.contains(&node.offset()));
    (only_letterspacing && is_all).then(|| hash.offset()..call.range().end)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use typst::foundations::Datetime;
    use typst::syntax::Side;

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;
    use crate::world::World;

    const WORDS: &str = "The printers of the town kept their type in wooden cases near the \
        window, where the light was good until late in the afternoon. Each evening an apprentice \
        put the letters back, and in the morning the compositors began again with clean hands.";

    fn page(width: u32, text: &str) -> String {
        format!(
            "#set page(width: {width}pt, height: 300pt, margin: 30pt)\n\
             #set text(size: 10pt, hyphenate: false)\n\
             #set par(justify: true)\n{text}"
        )
    }

    fn analysis(text: &str) -> Analysis {
        let today = Datetime::from_ymd(2026, 11, 15).unwrap();
        let world = Mutex::new(World::new(Arc::new(Fonts::embedded()), Some(today)));
        analyze(&world, text).analysis.unwrap()
    }

    fn trials(analysis: &Analysis, stop: &Stop) -> Vec<Trial> {
        let settings = TypesetSettings::default();
        let problem = &analysis.quality(&settings)[0];
        let mut trials = Vec::new();
        analysis.repair(problem, &settings, stop, |trial| trials.push(trial));
        trials
    }

    fn repairs(text: &str) -> Vec<Repair> {
        trials(&analysis(text), &Stop::new(Duration::MAX))
            .into_iter()
            .filter_map(|trial| trial.repair)
            .collect()
    }

    fn applied(text: &str, repair: &Repair) -> String {
        let SourceRange::Main(range) = repair.source.clone() else {
            panic!("the paragraph is in a different file");
        };
        assert_eq!(text[range.clone()], repair.before);
        let [(start, opening), (end, closing)] = repair.edits.clone();
        let mut text = text.to_owned();
        text.replace_range(end, &closing);
        text.replace_range(start, &opening);
        text
    }

    #[test]
    fn a_repair_corrects_a_paragraph_with_wide_word_spaces() {
        let text = page(228, WORDS);
        let before = analysis(&text);
        assert_eq!(before.quality(&TypesetSettings::default()).len(), 2);

        let repairs = repairs(&text);

        assert_eq!(repairs.len(), 1);
        assert_eq!(repairs[0].change, -25);
        let corrected = applied(&text, &repairs[0]);
        assert_eq!(
            corrected,
            page(228, &format!("#text(tracking: -0.0025em)[{WORDS}]"))
        );
        let after = analysis(&corrected);
        assert_eq!(after.quality(&TypesetSettings::default()).len(), 0);
    }

    #[test]
    fn the_output_of_a_repair_has_the_same_pages_as_the_changed_text() {
        let text = page(228, WORDS);
        let repair = repairs(&text).remove(0);

        let after = analysis(&applied(&text, &repair));

        let shown = repair.output.analysis.as_ref().unwrap();
        let prints = |analysis: &Analysis| page_prints(analysis.shared_document().unwrap());
        assert_eq!(prints(shown), prints(&after));
    }

    #[test]
    fn a_repair_tells_which_pages_change() {
        let text = page(
            228,
            &format!("Before.\n#pagebreak()\n{WORDS}\n#pagebreak()\nAfter."),
        );

        assert_eq!(repairs(&text)[0].pages, [1]);
    }

    #[test]
    fn a_second_repair_replaces_the_letterspacing_of_the_first_one() {
        let wide = format!("#text(tracking: 0.004em)[{WORDS}]");
        let text = page(228, &format!("First.\n\n{wide}\n\nLast."));

        let repairs = repairs(&text);

        assert!(!repairs.is_empty());
        for repair in &repairs {
            assert_eq!(repair.before, wide);
            assert!(applied(&text, repair).matches("tracking").count() < 2);
        }
    }

    #[test]
    fn a_repair_adds_to_the_letterspacing_of_the_text() {
        let spaced = |width| page(width, &format!("#set text(tracking: 0.02em)\n\n{WORDS}"));
        let text = (200..300)
            .map(spaced)
            .find(|text| {
                let quality = analysis(text).quality(&TypesetSettings::default());
                !quality.is_empty() && !repairs(text).is_empty()
            })
            .unwrap();

        let repair = repairs(&text).remove(0);

        let value = f64::from(200 + repair.change) / EM;
        assert_eq!(repair.edits[0].1, format!("#text(tracking: {value}em)["));
    }

    #[test]
    fn a_change_that_moves_the_problem_to_the_next_paragraph_is_not_a_repair() {
        let analysis = analysis(&page(228, WORDS));
        let settings = TypesetSettings::default();
        let problem = &analysis.quality(&settings)[0];
        let mut bench = Bench::new(&analysis, problem, &settings).unwrap();
        let loose = bench.paragraphs[0].clone();
        bench.paragraphs.push(vec![loose[0].clone()]);

        assert!(bench.causes_a_problem(&[Vec::new(), loose]));
        assert!(!bench.causes_a_problem(&[Vec::new(), Vec::new()]));
    }

    #[test]
    fn a_stopped_repair_gives_no_more_trials() {
        let stop = Stop::new(Duration::MAX);
        stop.cancel();

        assert!(trials(&analysis(&page(228, WORDS)), &stop).is_empty());
    }

    #[test]
    fn a_repair_of_a_chapter_gives_the_file_of_the_chapter() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("one.typ"), WORDS).unwrap();
        let text = page(228, "#include \"one.typ\"");
        std::fs::write(folder.path().join("main.typ"), &text).unwrap();
        let world = Mutex::new(World::open(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 15),
            folder.path().to_path_buf(),
            "main.typ".as_ref(),
        ));
        let analysis = analyze(&world, &text).analysis.unwrap();

        let trials = trials(&analysis, &Stop::new(Duration::MAX));

        let repair = trials.into_iter().find_map(|trial| trial.repair).unwrap();
        assert_eq!(
            repair.source,
            SourceRange::File("one.typ".into(), 0..WORDS.len())
        );
    }

    #[test]
    fn repairs_that_change_the_fewest_pages_come_first_and_only_three_stay() {
        let repair = |change, pages: usize| Repair {
            change,
            source: SourceRange::Main(0..0),
            before: String::new(),
            edits: Default::default(),
            pages: (0..pages).collect(),
            output: Arc::new(Output::default()),
        };
        let mut repairs = vec![
            repair(-25, 9),
            repair(-100, 1),
            repair(50, 1),
            repair(75, 2),
        ];

        sort_repairs(&mut repairs);

        let changes: Vec<i32> = repairs.iter().map(|repair| repair.change).collect();
        assert_eq!(changes, [50, -100, 75]);
    }

    fn paragraph_of<'a>(text: &'a str, word: &str) -> Option<(&'a str, &'a str)> {
        let source = Source::detached(text);
        let root = LinkedNode::new(source.root());
        let leaf = root.leaf_at(text.find(word).unwrap(), Side::After).unwrap();
        let place = places_around(&leaf).into_iter().next()?;
        Some((&text[place.all], &text[place.text]))
    }

    #[test]
    fn a_paragraph_ends_at_the_blocks_around_it() {
        for (text, paragraph) in [
            (
                "One.\n\nThe *word* here.\nMore.\n\nTwo.",
                "The *word* here.\nMore.",
            ),
            ("= Title <title>\nThe word.", "The word."),
            ("- The word\n  goes on.\n- Two.", "The word\n  goes on."),
            ("#set text(red)\nThe word.\n#let x = 1", "The word."),
            (
                "Before $ x $ <eq>\nthe word $x$ here.",
                "the word $x$ here.",
            ),
            ("#figure[Image] <fig>\nThe word.", "The word."),
            ("#theorem(name: [One])[\n  The word.\n]", "The word."),
            ("The word. // A comment.", "The word."),
            ("#emph[Many] of the word.", "#emph[Many] of the word."),
        ] {
            let found = paragraph_of(text, "word");
            assert_eq!(found, Some((paragraph, paragraph)), "{text}");
        }
    }

    #[test]
    fn a_heading_is_not_a_paragraph() {
        assert_eq!(paragraph_of("= The word\nText.", "word"), None);
    }

    #[test]
    fn a_repaired_paragraph_is_found_with_its_letterspacing() {
        let repaired = "#text(tracking: 0.005em)[The word.]";
        let red = "#text(red, tracking: 0.005em)[The word.]";

        assert_eq!(
            paragraph_of(repaired, "word"),
            Some((repaired, "The word."))
        );
        assert_eq!(paragraph_of(red, "word"), Some(("The word.", "The word.")));
    }
}
