use std::ops::Range;

use presswork_language::word_count;
use typst::syntax::Source;

use crate::ide::Analysis;
use crate::outline::Heading;
use crate::prose::{Height, Prose, runs};

#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
    pub heading: Heading,
    pub words: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Words {
    pub before: usize,
    pub chapters: Vec<Chapter>,
}

impl Words {
    #[must_use]
    pub fn total(&self) -> usize {
        self.before
            + self
                .chapters
                .iter()
                .map(|chapter| chapter.words)
                .sum::<usize>()
    }
}

impl Analysis {
    #[must_use]
    pub fn words(&self) -> Words {
        let contents = self.contents();
        let headings: Vec<(Height, Heading)> = self
            .outline()
            .into_iter()
            .filter(|heading| !contents.contains(&heading.source))
            .filter_map(|heading| {
                let point = heading.point?;
                Some(((point.page, point.y), heading))
            })
            .collect();
        let highest = headings.iter().map(|(_, heading)| heading.level).min();
        let starts: Vec<Height> = headings
            .iter()
            .filter(|(_, heading)| Some(heading.level) == highest)
            .map(|(height, _)| *height)
            .collect();
        let mut counts = vec![0; starts.len() + 1];
        for prose in self.prose() {
            let titles = titles(&prose, &headings);
            for run in &prose.runs {
                let title = titles
                    .partition_point(|(range, _)| range.start <= run.range.start)
                    .checked_sub(1)
                    .and_then(|index| titles.get(index))
                    .filter(|(range, _)| range.contains(&run.range.start));
                let height = title.map_or(run.height, |(_, height)| *height);
                let chapter = starts.partition_point(|start| *start <= height);
                counts[chapter] += word_count(prose.text(run));
            }
        }
        let mut counts = counts.into_iter();
        Words {
            before: counts.next().unwrap_or_default(),
            chapters: headings
                .into_iter()
                .map(|(_, heading)| heading)
                .filter(|heading| Some(heading.level) == highest)
                .zip(counts)
                .map(|(heading, words)| Chapter { heading, words })
                .collect(),
        }
    }
}

fn titles(prose: &Prose, headings: &[(Height, Heading)]) -> Vec<(Range<usize>, Height)> {
    let mut titles: Vec<_> = headings
        .iter()
        .filter_map(|(height, heading)| {
            let range = prose.range_of(heading.source.as_ref()?)?;
            Some((range, *height))
        })
        .collect();
    titles.sort_by_key(|(range, _)| range.start);
    titles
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

        assert_eq!(analysis.words().total(), 3 + 3 + 2);
    }

    fn words(text: &str) -> Words {
        let world = Mutex::new(World::new(Arc::new(Fonts::embedded()), None));
        analyze(&world, text).analysis.unwrap().words()
    }

    fn table(words: &Words) -> Vec<(&str, usize)> {
        words
            .chapters
            .iter()
            .map(|chapter| (chapter.heading.title.as_str(), chapter.words))
            .collect()
    }

    #[test]
    fn each_chapter_counts_its_words_with_its_title() {
        let words = words(
            "#outline()\nOne dedication.\n#pagebreak()\n= Paper and ink\nThree more words.\n\
             == Weights\nHeavy.\n= Binding\n#pagebreak()\nGlue it#footnote[Dry it well.].",
        );

        assert_eq!(words.before, 2);
        assert_eq!(
            table(&words),
            [("Paper and ink", 3 + 3 + 1 + 1), ("Binding", 1 + 2 + 3)]
        );
        assert_eq!(words.chapters[1].heading.page.as_deref(), Some("2"));
        assert_eq!(words.total(), 16);
    }

    #[test]
    fn a_document_without_headings_has_no_chapters() {
        let words = words("Only two.");

        assert_eq!(
            words,
            Words {
                before: 2,
                chapters: Vec::new()
            }
        );
    }
}
