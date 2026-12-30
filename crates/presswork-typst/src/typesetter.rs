use std::path::Path;

use presswork_project::TypesetSettings;
use typst::World as _;
use typst::foundations::Value;
use typst::syntax::ast::{self, AstNode as _};
use typst::syntax::{LinkedNode, Source, SyntaxNode};

use crate::compile::{Compilation, Diagnostic, clean_cache, compile_beside};
use crate::ide::Analysis;
use crate::layout::{Layout, Place};
use crate::outline::{SourceRange, text_of};
use crate::preflight::Problem;
use crate::render::page_picture;
use crate::signature::{SignatureParam, params_of};
use crate::world::World;

/// The result for one document. The pages are empty if there is an error.
#[derive(Debug, Clone, PartialEq)]
pub struct Typeset {
    pub messages: Vec<Message>,
    pub layout: Layout,
    pub problems: Vec<(Problem, Option<Place>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub diagnostic: Diagnostic,
    pub place: Option<Place>,
    /// The line of the source with the fault, and the length of the fault in it.
    pub excerpt: Option<(String, usize)>,
}

/// A name that a package gives to a document. A name without parameters is not a function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageItem {
    pub name: String,
    pub params: Option<Vec<SignatureParam>>,
}

/// Typesets one document after another in the same project. Each document starts
/// from nothing, as for an export, and only the files that changed are read.
#[derive(Debug)]
pub struct Typesetter {
    world: World,
}

impl Typesetter {
    #[must_use]
    pub fn new(world: World) -> Self {
        Self { world }
    }

    /// `None` if the path is not in the project.
    pub fn typeset(
        &mut self,
        main: &Path,
        text: &str,
        inputs: &[(&str, String)],
        settings: &TypesetSettings,
    ) -> Option<Typeset> {
        let (world, compilation) = self.compile(main, text, inputs)?;
        let messages = compilation.diagnostics.into_iter();
        let messages = messages.map(|message| located(&world, message)).collect();
        let analysis = Analysis::new(world, compilation.document);
        let problems = analysis.quality(settings).into_iter().map(|problem| {
            let place = problem.source.as_ref();
            let place = place.and_then(|range| text_of(analysis.world(), range));
            (problem, place.map(|(_, place)| place))
        });
        Some(Typeset {
            messages,
            problems: problems.collect(),
            layout: analysis.layout().unwrap_or_default(),
        })
    }

    /// A PNG file with one page of a document. `None` if the document does not have the page,
    /// or if the file has too many bytes.
    pub fn picture(
        &mut self,
        main: &Path,
        text: &str,
        inputs: &[(&str, String)],
        page: usize,
        most_bytes: usize,
    ) -> Option<Vec<u8>> {
        let (_, compilation) = self.compile(main, text, inputs)?;
        page_picture(&compilation.document?, page, most_bytes)
    }

    fn compile(
        &mut self,
        main: &Path,
        text: &str,
        inputs: &[(&str, String)],
    ) -> Option<(World, Compilation)> {
        self.world.read_files_again();
        let mut world = self.world.for_document(main, inputs)?;
        world.set_main_text(text);
        let compilation = compile_beside(&world);
        clean_cache(false);
        Some((world, compilation))
    }

    /// The name and version for an import of the package in the folder of the project.
    #[must_use]
    pub fn package(&self) -> Option<String> {
        self.world.own_package()
    }

    /// The names of the package in the folder of the project. `None` if Typst cannot
    /// read the package.
    pub fn package_items(&mut self) -> Option<Vec<PackageItem>> {
        self.world.read_files_again();
        let mut world = self.world.for_document(Path::new("package.typ"), &[])?;
        world.set_main_text(&format!("#import \"{}\"", world.own_package()?));
        let source = world.source(world.main()).ok()?;
        let module = imported(&world, &source)?;
        let mut items: Vec<PackageItem> = module
            .scope()?
            .iter()
            .map(|(name, binding)| PackageItem {
                name: name.to_string(),
                params: match binding.read() {
                    Value::Func(func) => params_of(&world, func).or_else(|| Some(Vec::new())),
                    _ => None,
                },
            })
            .collect();
        items.sort_by(|one, other| one.name.cmp(&other.name));
        Some(items)
    }
}

fn imported(world: &World, source: &Source) -> Option<Value> {
    let root = LinkedNode::new(source.root());
    let import = source
        .root()
        .children()
        .find_map(SyntaxNode::cast::<ast::ModuleImport<'_>>)?;
    typst_ide::analyze_import(world, &root.find(import.source().span())?)
}

fn located(world: &World, diagnostic: Diagnostic) -> Message {
    let found = diagnostic
        .source
        .as_ref()
        .and_then(|range| Some((range, text_of(world, range)?)));
    let Some((range, (source, place))) = found else {
        return Message {
            place: None,
            excerpt: None,
            diagnostic,
        };
    };
    let range = match range {
        SourceRange::Main(range) | SourceRange::File(_, range) => range,
    };
    let excerpt = source
        .lines()
        .line_to_range(place.line - 1)
        .and_then(|line| {
            let line = source.text().get(line)?.trim_end();
            let rest = line.chars().skip(place.column - 1).count();
            let fault = source.text().get(range.clone())?.chars().count();
            Some((line.to_owned(), fault.min(rest)))
        });
    Message {
        place: Some(place),
        excerpt,
        diagnostic,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use super::*;
    use crate::fonts::Fonts;
    use crate::preflight::ProblemKind;

    fn typesetter(root: &Path) -> Typesetter {
        let fonts = Arc::new(Fonts::embedded());
        let main = Path::new("main.typ");
        Typesetter::new(World::open(fonts, None, root.to_path_buf(), main))
    }

    fn package(root: &Path, text: &str) -> Typesetter {
        let manifest =
            "[package]\nname = \"letterhead\"\nversion = \"1.2.0\"\nentrypoint = \"lib.typ\"\n";
        fs::write(root.join("typst.toml"), manifest).unwrap();
        fs::write(root.join("lib.typ"), text).unwrap();
        Typesetter::new(typesetter(root).world.with_own_package(root))
    }

    fn settings() -> TypesetSettings {
        TypesetSettings::default()
    }

    fn typeset(typesetter: &mut Typesetter, text: &str) -> Typeset {
        typesetter
            .typeset(Path::new("main.typ"), text, &[], &settings())
            .unwrap()
    }

    fn words(layout: &Layout) -> Vec<&str> {
        let lines = layout.pages.iter().flat_map(|page| &page.lines);
        lines.map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn each_document_has_its_own_text_and_inputs() {
        let folder = tempfile::tempdir().unwrap();
        let mut typesetter = typesetter(folder.path());
        let text = "#sys.inputs.word";

        for word in ["First", "Second"] {
            let inputs = [("word", word.to_owned())];
            let typeset = typesetter
                .typeset(Path::new("tests/test_a.typ"), text, &inputs, &settings())
                .unwrap();

            assert_eq!(typeset.messages, []);
            assert_eq!(words(&typeset.layout), [word]);
        }
    }

    #[test]
    fn a_change_of_an_imported_file_is_in_the_next_document() {
        let folder = tempfile::tempdir().unwrap();
        let mut typesetter = typesetter(folder.path());

        for word in ["Before", "After"] {
            fs::write(folder.path().join("part.typ"), word).unwrap();
            let typeset = typeset(&mut typesetter, "#include \"part.typ\"");

            assert_eq!(words(&typeset.layout), [word]);
        }
    }

    #[test]
    fn an_error_gives_a_message_and_no_pages() {
        let folder = tempfile::tempdir().unwrap();

        let typeset = typeset(&mut typesetter(folder.path()), "Ink\n  è #unknown + 1");

        let [message] = &typeset.messages[..] else {
            panic!("{:?}", typeset.messages);
        };
        let place = message.place.as_ref().unwrap();
        assert_eq!((place.line, place.column), (2, 6));
        assert_eq!(
            message.excerpt,
            Some(("  è #unknown + 1".to_owned(), "unknown".len()))
        );
        assert_eq!(typeset.layout, Layout::default());
    }

    #[test]
    fn a_fault_over_two_lines_ends_with_the_first_line() {
        let folder = tempfile::tempdir().unwrap();

        let typeset = typeset(
            &mut typesetter(folder.path()),
            "#figure(\n  [a],\n  size: 1,\n)",
        );

        let lengths: Vec<_> = typeset
            .messages
            .iter()
            .filter_map(|message| message.excerpt.as_ref())
            .map(|(line, length)| (line.as_str(), *length))
            .collect();
        assert_eq!(lengths, [("  size: 1,", "size: 1".len())]);
    }

    #[test]
    fn the_checks_of_the_project_give_problems_with_their_place() {
        let folder = tempfile::tempdir().unwrap();
        let text = "#set page(margin: 2cm)\n\n#move(dx: -1.5cm)[Outside]";

        let typeset = typeset(&mut typesetter(folder.path()), text);

        let [(problem, Some(place))] = &typeset.problems[..] else {
            panic!("{:?}", typeset.problems);
        };
        assert!(matches!(problem.kind, ProblemKind::OutsideMargins { .. }));
        assert_eq!(place.line, 3);
    }

    #[test]
    fn a_package_gives_its_names() {
        let folder = tempfile::tempdir().unwrap();
        let text =
            "#let _paper = 1\n#let letter(to, body, first-line: 1, ..more) = body\n#let title = 2";
        let mut typesetter = package(folder.path(), text);

        let items = typesetter.package_items().unwrap();

        let names: Vec<_> = items.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, ["_paper", "letter", "title"]);
        let params = items[1].params.as_ref().unwrap();
        let params: Vec<_> = params
            .iter()
            .map(|param| (param.name.as_str(), param.positional, param.variadic))
            .collect();
        assert_eq!(
            params,
            [
                ("to", true, false),
                ("body", true, false),
                ("first-line", false, false),
                ("more", true, true)
            ]
        );
        assert_eq!(items[2].params, None);
    }

    #[test]
    fn a_package_with_a_fault_has_no_names_and_shows_the_fault() {
        let folder = tempfile::tempdir().unwrap();
        let mut typesetter = package(folder.path(), "#let a = 1\n#let b = c");

        let typeset = typeset(&mut typesetter, "#import \"@preview/letterhead:1.2.0\"");

        assert_eq!(typesetter.package_items(), None);
        let place = typeset.messages[0].place.as_ref().unwrap();
        assert_eq!((place.file.as_str(), place.line), ("lib.typ", 2));
    }

    #[test]
    fn a_package_imports_its_own_files() {
        let folder = tempfile::tempdir().unwrap();
        let mut typesetter = package(folder.path(), "#let name = [Ink]");

        for (version, count) in [("1.2.0", 0), ("1.3.0", 1)] {
            let text = format!("#import \"@local/letterhead:{version}\": name\n#name");
            let messages = typeset(&mut typesetter, &text).messages;

            assert_eq!(messages.len(), count, "{version}: {messages:?}");
        }
    }
}
