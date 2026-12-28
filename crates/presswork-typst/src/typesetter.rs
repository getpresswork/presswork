use std::path::Path;

use crate::compile::{Diagnostic, clean_cache, compile_beside};
use crate::ide::Analysis;
use crate::layout::Layout;
use crate::world::World;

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

    /// The messages and the pages of a document. The pages are empty if there is
    /// an error. `None` if the path is not in the project.
    pub fn typeset(
        &mut self,
        main: &Path,
        text: &str,
        inputs: &[(&str, String)],
    ) -> Option<(Vec<Diagnostic>, Layout)> {
        self.world.read_files_again();
        let mut world = self.world.for_document(main, inputs)?;
        world.set_main_text(text);
        let compilation = compile_beside(&world);
        clean_cache(false);
        let layout = Analysis::new(world, compilation.document).layout();
        Some((compilation.diagnostics, layout.unwrap_or_default()))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use super::*;
    use crate::fonts::Fonts;

    fn typesetter(root: &Path) -> Typesetter {
        let fonts = Arc::new(Fonts::embedded());
        let main = Path::new("main.typ");
        Typesetter::new(World::open(fonts, None, root.to_path_buf(), main))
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
            let (messages, layout) = typesetter
                .typeset(Path::new("tests/test_a.typ"), text, &inputs)
                .unwrap();

            assert_eq!(messages, []);
            assert_eq!(words(&layout), [word]);
        }
    }

    #[test]
    fn a_change_of_an_imported_file_is_in_the_next_document() {
        let folder = tempfile::tempdir().unwrap();
        let mut typesetter = typesetter(folder.path());

        for word in ["Before", "After"] {
            fs::write(folder.path().join("part.typ"), word).unwrap();
            let (_, layout) = typesetter
                .typeset(Path::new("main.typ"), "#include \"part.typ\"", &[])
                .unwrap();

            assert_eq!(words(&layout), [word]);
        }
    }

    #[test]
    fn an_error_gives_a_message_and_no_pages() {
        let folder = tempfile::tempdir().unwrap();

        let (messages, layout) = typesetter(folder.path())
            .typeset(Path::new("main.typ"), "#unknown", &[])
            .unwrap();

        assert_eq!(messages.len(), 1);
        assert_eq!(layout, Layout::default());
    }

    #[test]
    fn a_package_imports_its_own_files() {
        let folder = tempfile::tempdir().unwrap();
        let manifest =
            "[package]\nname = \"letterhead\"\nversion = \"1.2.0\"\nentrypoint = \"lib.typ\"\n";
        fs::write(folder.path().join("typst.toml"), manifest).unwrap();
        fs::write(folder.path().join("lib.typ"), "#let name = [Ink]").unwrap();
        let world = typesetter(folder.path())
            .world
            .with_own_package(folder.path());
        let mut typesetter = Typesetter::new(world);

        for (version, count) in [("1.2.0", 0), ("1.3.0", 1)] {
            let text = format!("#import \"@local/letterhead:{version}\": name\n#name");
            let (messages, _) = typesetter
                .typeset(Path::new("main.typ"), &text, &[])
                .unwrap();

            assert_eq!(messages.len(), count, "{version}: {messages:?}");
        }
    }
}
