use presswork_language::word_count;
use typst::syntax::Source;

use crate::ide::Analysis;
use crate::prose::runs;

impl Analysis {
    #[must_use]
    pub fn word_count(&self) -> usize {
        self.prose()
            .iter()
            .flat_map(|prose| prose.runs.iter().map(|run| word_count(prose.text(run))))
            .sum()
    }
}

#[must_use]
pub fn count_words(text: &str) -> usize {
    let source = Source::detached(text);
    runs(&source)
        .into_iter()
        .map(|(range, _)| word_count(&source.text()[range]))
        .sum()
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;
    use crate::world::World;

    #[test]
    fn only_the_text_for_the_reader_counts() {
        assert_eq!(count_words("Good *paper* doesn't fade."), 4);
        assert_eq!(
            count_words("= Paper\n// Not this.\n#let a = \"nor this\"\n$ x^2 $ `raw`\n- One"),
            2
        );
        assert_eq!(count_words(""), 0);
    }

    #[test]
    fn a_document_counts_all_its_files_and_each_text_one_time() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("one.typ"), "Three more words.").unwrap();
        let text = "#set page(numbering: \"1\")\n#outline()\n= Paper and ink\n\
                    #include \"one.typ\"\n#let unused = [Not here]\n#footnote[Dry it.]";
        std::fs::write(folder.path().join("main.typ"), text).unwrap();
        let world = Mutex::new(World::open(
            Arc::new(Fonts::embedded()),
            None,
            folder.path().to_path_buf(),
            Path::new("main.typ"),
        ));

        let analysis = analyze(&world, text).analysis.unwrap();

        assert_eq!(analysis.word_count(), 3 + 3 + 2);
    }
}
