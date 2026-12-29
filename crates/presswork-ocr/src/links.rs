//! The links on the pages of a PDF file, and its table of contents.

use std::collections::{HashMap, HashSet};

use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::{
    Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, String as PdfString,
};
use hayro_interpret::hayro_syntax::page::Page;
use kurbo::{Affine, Point};

use crate::labels::text_string;
use crate::reader::Area;

const MAX_DEPTH: usize = 32;
const MAX_ENTRIES: usize = 10_000;

/// A place in the file. The top is in points from the top of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Destination {
    pub page: usize,
    pub top: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Place(Destination),
    Address(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub area: Area,
    pub target: Target,
}

/// An entry of the table of contents. The first level has the depth 0.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub title: String,
    pub depth: usize,
    pub place: Destination,
}

/// Finds the place of a destination, which can be a name in the file.
pub(crate) struct Destinations<'a> {
    pdf: &'a Pdf,
    pages: HashMap<ObjectIdentifier, usize>,
    names: HashMap<Vec<u8>, Object<'a>>,
}

fn catalog(pdf: &Pdf) -> Option<Dict<'_>> {
    let xref = pdf.xref();
    xref.get::<Dict<'_>>(xref.root_id())
}

impl<'a> Destinations<'a> {
    pub(crate) fn new(pdf: &'a Pdf) -> Self {
        let pages = pdf
            .pages()
            .iter()
            .enumerate()
            .filter_map(|(index, page)| Some((page.raw().obj_id()?, index)))
            .collect();
        let mut names = HashMap::new();
        if let Some(catalog) = catalog(pdf) {
            if let Some(old) = catalog.get::<Dict<'_>>(b"Dests") {
                for name in old.keys() {
                    if let Some(place) = old.get::<Object<'_>>(&*name) {
                        names.insert(name.to_vec(), place);
                    }
                }
            }
            let tree = catalog
                .get::<Dict<'_>>(b"Names")
                .and_then(|names| names.get::<Dict<'_>>(b"Dests"));
            if let Some(tree) = tree {
                collect_names(&tree, &mut names, 0);
            }
        }
        Self { pdf, pages, names }
    }

    fn place(&self, destination: &Object<'_>, depth: usize) -> Option<Destination> {
        if depth > MAX_DEPTH {
            return None;
        }
        match destination {
            Object::Array(place) => self.place_of(place),
            Object::Dict(place) => self.place(&place.get::<Object<'_>>(b"D")?, depth + 1),
            Object::Name(name) => self.place(self.names.get(&**name)?, depth + 1),
            Object::String(name) => self.place(self.names.get(name.as_ref())?, depth + 1),
            _ => None,
        }
    }

    fn place_of(&self, place: &Array<'_>) -> Option<Destination> {
        let index = match place.raw_iter().next()? {
            MaybeRef::Ref(page) => *self.pages.get(&page.into())?,
            MaybeRef::NotRef(Object::Number(index)) => usize::try_from(index.as_i64()).ok()?,
            MaybeRef::NotRef(_) => return None,
        };
        let page = self.pdf.pages().get(index)?;
        let parts: Vec<Object<'_>> = place.iter::<Object<'_>>().skip(1).collect();
        let number = |at: usize| match parts.get(at) {
            Some(Object::Number(number)) => Some(number.as_f64()),
            _ => None,
        };
        let height = match parts.first() {
            Some(Object::Name(kind)) => match &**kind {
                b"XYZ" => number(2),
                b"FitH" | b"FitBH" => number(1),
                b"FitR" => number(4),
                _ => None,
            },
            _ => None,
        };
        let top = height.map_or(0.0, |height| on_page(page, 0.0, height).1);
        Some(Destination {
            page: index,
            top: top.clamp(0.0, page.render_dimensions().1),
        })
    }

    fn target(&self, item: &Dict<'_>) -> Option<Target> {
        if let Some(place) = item.get::<Object<'_>>(b"Dest") {
            return self.place(&place, 0).map(Target::Place);
        }
        let action = item.get::<Dict<'_>>(b"A")?;
        match &*action.get::<Name<'_>>(b"S")? {
            b"GoTo" => {
                let place = action.get::<Object<'_>>(b"D")?;
                self.place(&place, 0).map(Target::Place)
            }
            b"URI" => {
                let address = action.get::<PdfString<'_>>(b"URI")?;
                let address = String::from_utf8_lossy(address.as_ref()).into_owned();
                is_web(&address).then_some(Target::Address(address))
            }
            _ => None,
        }
    }

    pub(crate) fn links(&self, page: &Page<'_>) -> Vec<Link> {
        let Some(annotations) = page.raw().get::<Array<'_>>(b"Annots") else {
            return Vec::new();
        };
        annotations
            .iter::<Dict<'_>>()
            .filter(|item| item.get::<Name<'_>>(b"Subtype").as_deref() == Some(b"Link"))
            .filter_map(|item| {
                let [left, bottom, right, top] = item.get::<[f64; 4]>(b"Rect")?;
                Some(Link {
                    area: area(page, (left, bottom), (right, top)),
                    target: self.target(&item)?,
                })
            })
            .collect()
    }

    pub(crate) fn contents(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        let outline = catalog(self.pdf).and_then(|catalog| catalog.get::<Dict<'_>>(b"Outlines"));
        if let Some(outline) = outline {
            self.collect_entries(&outline, 0, &mut HashSet::new(), &mut entries);
        }
        entries
    }

    fn collect_entries(
        &self,
        parent: &Dict<'_>,
        depth: usize,
        seen: &mut HashSet<ObjectIdentifier>,
        entries: &mut Vec<Entry>,
    ) {
        if depth > MAX_DEPTH {
            return;
        }
        let mut next = linked(parent, b"First", seen);
        while let Some(item) = next.filter(|_| entries.len() < MAX_ENTRIES) {
            let title = item
                .get::<PdfString<'_>>(b"Title")
                .map(|title| text_string(title.as_bytes()));
            if let (Some(title), Some(Target::Place(place))) = (title, self.target(&item)) {
                entries.push(Entry {
                    title: title.split_whitespace().collect::<Vec<_>>().join(" "),
                    depth,
                    place,
                });
            }
            self.collect_entries(&item, depth + 1, seen, entries);
            next = linked(&item, b"Next", seen);
        }
    }
}

/// Gives the entry below the key one time, because a broken file can point back to an entry.
fn linked<'a>(
    item: &Dict<'a>,
    key: &[u8],
    seen: &mut HashSet<ObjectIdentifier>,
) -> Option<Dict<'a>> {
    let is_new = item
        .get_ref(key)
        .is_none_or(|reference| seen.insert(reference.into()));
    is_new.then(|| item.get::<Dict<'a>>(key)).flatten()
}

fn collect_names<'a>(node: &Dict<'a>, names: &mut HashMap<Vec<u8>, Object<'a>>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    if let Some(pairs) = node.get::<Array<'_>>(b"Names") {
        let mut items = pairs.flex_iter();
        while let (Some(name), Some(place)) =
            (items.next::<PdfString<'_>>(), items.next::<Object<'_>>())
        {
            names.insert(name.as_ref().to_vec(), place);
        }
    }
    if let Some(kids) = node.get::<Array<'_>>(b"Kids") {
        for kid in kids.iter::<Dict<'_>>() {
            collect_names(&kid, names, depth + 1);
        }
    }
}

/// A file must not start a program, so only the addresses of web pages are links.
fn is_web(address: &str) -> bool {
    let address = address.to_ascii_lowercase();
    address.starts_with("https://") || address.starts_with("http://")
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the places on a page fit into f32"
)]
fn on_page(page: &Page<'_>, x: f64, y: f64) -> (f32, f32) {
    let place = Affine::new(page.initial_transform(true).as_coeffs()) * Point::new(x, y);
    (place.x as f32, place.y as f32)
}

fn area(page: &Page<'_>, corner: (f64, f64), opposite: (f64, f64)) -> Area {
    let (first, second) = (
        on_page(page, corner.0, corner.1),
        on_page(page, opposite.0, opposite.1),
    );
    Area {
        x: first.0.min(second.0),
        y: first.1.min(second.1),
        width: (first.0 - second.0).abs(),
        height: (first.1 - second.1).abs(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::PdfReader;
    use crate::testing::{TestPage, lines, pdf_of};

    const CATALOG: &str = "/Outlines << /First << /Title (On  paper) /Dest [4 0 R /XYZ 72 742 0] \
        /First << /Title (Grain) /A << /S /GoTo /D (grain) >> >> \
        /Next << /Title (Ink) /Dest /ink >> >> >> \
        /Dests << /ink << /D [6 0 R /Fit] >> >> \
        /Names << /Dests << /Kids [<< /Names [(grain) [0 /FitH 442]] >>] >> >>";
    const LINKS: &str = "<< /Subtype /Link /Rect [72 742 172 756] /Dest [6 0 R /XYZ 0 642 0] >> \
        << /Subtype /Link /Rect [72 700 172 714] /A << /S /URI /URI (https://example.com/ink) >> >> \
        << /Subtype /Link /Rect [72 600 172 614] /A << /S /URI /URI (file:///bin/sh) >> >> \
        << /Subtype /Link /Rect [72 500 172 514] /A << /S /Launch /F (sh) >> >> \
        << /Subtype /Link /Rect [72 400 172 414] /Dest [99 0 R /Fit] >> \
        << /Subtype /Text /Rect [72 300 172 314] /Dest [6 0 R /Fit] >>";

    fn book() -> PdfReader {
        PdfReader::open(pdf_of(
            &[
                TestPage::Linked {
                    content: lines(&["Good paper."]),
                    annotations: LINKS,
                },
                TestPage::Text(lines(&["The ink must dry."])),
            ],
            CATALOG,
        ))
        .unwrap()
    }

    fn links_of(reader: &PdfReader, page: usize) -> Vec<Link> {
        let (sender, receiver) = mpsc::channel();
        reader.links(page, move |links| {
            let _ = sender.send(links);
        });
        receiver.recv().unwrap()
    }

    #[test]
    fn the_table_of_contents_has_each_level_with_its_place() {
        let place = |page, top| Destination { page, top };
        let entry = |title: &str, depth, place| Entry {
            title: title.to_owned(),
            depth,
            place,
        };

        assert_eq!(
            book().contents(),
            [
                entry("On paper", 0, place(0, 100.0)),
                entry("Grain", 1, place(0, 400.0)),
                entry("Ink", 0, place(1, 0.0)),
            ]
        );
    }

    #[test]
    fn a_page_gives_the_links_to_places_in_the_file_and_to_the_web() {
        let reader = book();

        let area = |y| Area {
            x: 72.0,
            y,
            width: 100.0,
            height: 14.0,
        };
        assert_eq!(
            links_of(&reader, 0),
            [
                Link {
                    area: area(86.0),
                    target: Target::Place(Destination {
                        page: 1,
                        top: 200.0
                    }),
                },
                Link {
                    area: area(128.0),
                    target: Target::Address("https://example.com/ink".to_owned()),
                },
            ]
        );
        assert_eq!(links_of(&reader, 1), []);
    }

    #[test]
    fn a_table_of_contents_that_points_to_itself_comes_to_an_end() {
        let entry = "] /Title (Paper) /Dest [4 0 R /Fit] /Next 6 0 R /First 6 0 R /Other [";
        let back = "] /Title (Ink) /Dest [6 0 R /Fit] /Next 4 0 R /First 4 0 R /Other [";
        let pages = [entry, back].map(|annotations| TestPage::Linked {
            content: String::new(),
            annotations,
        });

        let reader = PdfReader::open(pdf_of(&pages, "/Outlines << /First 4 0 R >>")).unwrap();

        let titles: Vec<&str> = reader
            .contents()
            .iter()
            .map(|entry| entry.title.as_str())
            .collect();
        assert_eq!(titles, ["Paper", "Ink"]);
    }
}
