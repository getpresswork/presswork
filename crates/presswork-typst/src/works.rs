use std::ops::Range;
use std::path::Path;

use typst::World as _;
use typst::foundations::NativeElement as _;
use typst::introspection::Introspector as _;
use typst::loading::DataSource;
use typst::model::BibliographyElem;
use typst::syntax::{LinkedNode, RootedPath, Side, Source, SyntaxKind};
use typst_layout::PagedDocument;

use crate::assist::Definition;
use crate::ide::project_path;
use crate::world::World;

/// The place of a cited work in the bibliography files of the document.
pub(crate) fn cited_at(
    world: &World,
    document: &PagedDocument,
    source: &Source,
    offset: usize,
) -> Option<Definition> {
    let key = key_at(source, offset)?;
    let found = document
        .introspector()
        .query(&BibliographyElem::ELEM.select());
    for content in &found {
        let Some(bibliography) = content.to_packed::<BibliographyElem>() else {
            continue;
        };
        for file in &bibliography.sources.source.0 {
            let DataSource::Path(written) = file else {
                continue;
            };
            let Ok(id) = written
                .resolve_if_some(content.span().id())
                .map(RootedPath::intern)
            else {
                continue;
            };
            let (Some(path), Ok(bytes)) = (project_path(id), world.file(id)) else {
                continue;
            };
            let place = std::str::from_utf8(&bytes)
                .ok()
                .and_then(|text| place_of(text, &path, &key));
            if let Some(range) = place {
                return Some(Definition::File(path, Some(range)));
            }
        }
    }
    None
}

fn key_at(source: &Source, offset: usize) -> Option<String> {
    let root = LinkedNode::new(source.root());
    [Side::After, Side::Before].into_iter().find_map(|side| {
        let leaf = root.leaf_at(offset, side)?;
        let text = leaf.leaf_text().as_str();
        match leaf.kind() {
            SyntaxKind::RefMarker => text.strip_prefix('@'),
            SyntaxKind::Label => text.strip_prefix('<')?.strip_suffix('>'),
            _ => None,
        }
        .map(str::to_owned)
    })
}

fn place_of(text: &str, path: &Path, key: &str) -> Option<Range<usize>> {
    let is_bibtex = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("bib"));
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let found = if is_bibtex {
            bibtex_key(line)
        } else {
            yaml_key(line)
        };
        if let Some((at, found)) = found
            && found == key
        {
            return Some(start + at..start + at + found.len());
        }
        start += line.len();
    }
    None
}

/// The entries of a Hayagriva file are the keys without an indent.
fn yaml_key(line: &str) -> Option<(usize, &str)> {
    let (key, _) = line.split_once(':')?;
    let name = key.trim_end().trim_matches(['"', '\'']);
    (!name.is_empty() && !name.starts_with([' ', '\t', '#', '-']))
        .then(|| (key.find(name).unwrap_or_default(), name))
}

fn bibtex_key(line: &str) -> Option<(usize, &str)> {
    let entry = line.trim_start().strip_prefix('@')?;
    let (_, rest) = entry.split_once(['{', '('])?;
    let name = rest.split([',', '}', ')']).next()?.trim();
    let at = line.len() - rest.len() + rest.find(name)?;
    (!name.is_empty()).then_some((at, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found<'a>(text: &'a str, file: &str, key: &str) -> Option<&'a str> {
        place_of(text, Path::new(file), key).map(|range| &text[range])
    }

    #[test]
    fn the_key_of_a_work_is_a_line_without_an_indent() {
        let text = "# press: no\npaper:\n  press: X\n\"press\":\n  type: Book\n";

        assert_eq!(
            place_of(text, Path::new("works.yml"), "press"),
            Some(31..36)
        );
        assert_eq!(found(text, "works.yml", "paper"), Some("paper"));
        assert_eq!(found(text, "works.yml", "type"), None);
    }

    #[test]
    fn a_bibtex_entry_starts_with_its_type_and_its_key() {
        let text = "@book{ morison,\n  title = {press},\n}\n@article{press, year = 1936}\n";

        assert_eq!(found(text, "works.bib", "morison"), Some("morison"));
        assert_eq!(
            place_of(text, Path::new("works.BIB"), "press"),
            text.rfind("press").map(|at| at..at + 5)
        );
        assert_eq!(found(text, "works.bib", "title"), None);
    }
}
