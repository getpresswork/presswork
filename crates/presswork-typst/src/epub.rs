use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};
use std::path::Path;

use data_encoding::BASE64;
use presswork_project::{Publication, is_isbn};
use sha2::{Digest as _, Sha256};
use typst::diag::{SourceDiagnostic, Warned};
use typst::model::Document as _;
use typst_html::{HtmlDocument, HtmlOptions, html};
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

use crate::export::ExportError;
use crate::markup::{Node, blocks_outside_text, escaped, parse, text_of, visit, write_nodes};
use crate::outline::source_range;
use crate::preflight::{Problem, ProblemKind};
use crate::stack::with_stack;
use crate::world::World;

const FRONT: &str = "front";
const NOTES: &str = "notes";
const CHAPTER_HEADING: &str = "h2";
const SECTION_HEADING: &str = "h3";
const LEFT_OUT: &str = " was ignored during HTML export";
/// An e-book has no pages, so its author does not expect an effect from these parts.
const ONLY_FOR_PAGES: [&str; 5] = ["colbreak", "flush", "page set rule", "pagebreak", "v"];
const EPUB: &str = "http://www.idpf.org/2007/ops";
const MATHML: &str = "http://www.w3.org/1998/Math/MathML";
const STYLE: &str = include_str!("epub.css");
const CONTAINER: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
    <container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\
    <rootfiles><rootfile full-path=\"EPUB/book.opf\" \
    media-type=\"application/oebps-package+xml\"/></rootfiles></container>\n";

const NOTES_TITLES: [(&str, &str); 31] = [
    ("ar", "ملاحظات"),
    ("bg", "Бележки"),
    ("cs", "Poznámky"),
    ("da", "Noter"),
    ("de", "Anmerkungen"),
    ("el", "Σημειώσεις"),
    ("es", "Notas"),
    ("et", "Märkused"),
    ("fi", "Viitteet"),
    ("hr", "Bilješke"),
    ("hu", "Jegyzetek"),
    ("it", "Note"),
    ("ja", "注"),
    ("ko", "주석"),
    ("lt", "Pastabos"),
    ("nb", "Noter"),
    ("nl", "Noten"),
    ("nn", "Notar"),
    ("no", "Noter"),
    ("pl", "Przypisy"),
    ("pt", "Notas"),
    ("ro", "Note"),
    ("ru", "Примечания"),
    ("sk", "Poznámky"),
    ("sl", "Opombe"),
    ("sr", "Напомене"),
    ("sv", "Noter"),
    ("tr", "Notlar"),
    ("uk", "Примітки"),
    ("vi", "Chú thích"),
    ("zh", "注释"),
];

#[derive(Debug)]
pub(crate) struct Epub {
    pub(crate) bytes: Vec<u8>,
    pub(crate) problems: Vec<Problem>,
}

#[derive(Debug, Default)]
struct About {
    title: String,
    authors: Vec<String>,
    language: String,
    details: Publication,
}

#[derive(Debug)]
struct Chapter {
    file: String,
    title: String,
    nodes: Vec<Node>,
}

#[derive(Debug, Clone)]
pub(crate) struct Picture {
    name: String,
    media: &'static str,
    bytes: Vec<u8>,
}

impl Picture {
    pub(crate) fn cover(path: &Path, bytes: Vec<u8>) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        let media = match extension.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "svg" => "image/svg+xml",
            _ => return None,
        };
        Some(Self {
            name: format!("images/cover.{extension}"),
            media,
            bytes,
        })
    }
}

struct Entry {
    title: String,
    target: String,
    sections: Vec<(String, String)>,
}

pub(crate) fn epub(
    world: &World,
    name: &str,
    modified: &str,
    cover: Option<&Picture>,
    mut details: Publication,
) -> Result<Epub, ExportError> {
    let world = world.for_html();
    let Warned { output, warnings } = with_stack(|| typst::compile::<HtmlDocument>(&world));
    let document = output.map_err(|errors| failed(&errors))?;
    let text = html(&document, &HtmlOptions::default()).map_err(|errors| failed(&errors))?;
    let problems = warnings
        .iter()
        .filter_map(|warning| {
            let element = warning.message.strip_suffix(LEFT_OUT)?;
            (!ONLY_FOR_PAGES.contains(&element)).then(|| Problem {
                page: None,
                page_name: None,
                kind: ProblemKind::NotInEpub {
                    element: element.to_owned(),
                },
                source: source_range(&world, warning.span),
                area: None,
            })
        })
        .collect();
    let info = document.info();
    if let Some(description) = &info.description
        && details.description.is_empty()
    {
        details.description = description.to_string();
    }
    let about = About {
        title: info
            .title
            .as_ref()
            .map_or_else(|| name.to_owned(), ToString::to_string),
        authors: info.author.iter().map(ToString::to_string).collect(),
        language: String::new(),
        details,
    };
    let bytes = book(&text, about, modified, cover)
        .map_err(|error| ExportError::Encode(error.to_string()))?;
    Ok(Epub { bytes, problems })
}

fn failed(errors: &[SourceDiagnostic]) -> ExportError {
    ExportError::Failed(
        errors
            .iter()
            .map(|error| error.message.to_string())
            .collect(),
    )
}

fn book(
    html: &str,
    mut about: About,
    modified: &str,
    cover: Option<&Picture>,
) -> zip::result::ZipResult<Vec<u8>> {
    let mut root = parse(html);
    let mut styles = String::new();
    let mut body = Vec::new();
    visit(&mut root, &mut |element| match element.name.as_str() {
        "html" => element
            .attribute("lang")
            .unwrap_or("en")
            .clone_into(&mut about.language),
        "style" => styles.push_str(&text_of(&element.children)),
        "body" => body = std::mem::take(&mut element.children),
        _ => {}
    });
    let mut body = blocks_outside_text(body);
    let pictures = take_pictures(&mut body);
    let notes = notes_title(&about.language);
    let mut chapters = chapters(body, &escaped(&about.title), notes);
    connect(&mut chapters);
    let entries: Vec<Entry> = chapters.iter().map(entry).collect();

    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    archive.start_file("mimetype", stored)?;
    archive.write_all(b"application/epub+zip")?;
    let mut add = |path: &str, bytes: &[u8]| -> zip::result::ZipResult<()> {
        archive.start_file(path, SimpleFileOptions::default())?;
        archive.write_all(bytes)?;
        Ok(())
    };
    add("META-INF/container.xml", CONTAINER.as_bytes())?;
    add(
        "EPUB/book.opf",
        package(&about, modified, &chapters, &pictures, cover).as_bytes(),
    )?;
    add("EPUB/nav.xhtml", contents(&about, &entries).as_bytes())?;
    // EPUBCheck does not know the flag `i`. Typst writes each of these values in lowercase.
    let styles = styles.replace("\" i]", "\"]");
    add("EPUB/style.css", format!("{STYLE}{styles}").as_bytes())?;
    for chapter in &chapters {
        add(
            &format!("EPUB/{}", chapter.file),
            page(
                &about.language,
                &named_or(&chapter.title, &about.title),
                &chapter.nodes,
            )
            .as_bytes(),
        )?;
    }
    for picture in pictures.iter().chain(cover) {
        add(&format!("EPUB/{}", picture.name), &picture.bytes)?;
    }
    Ok(archive.finish()?.into_inner())
}

fn title_of(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Text(text) => text.clone(),
            Node::Element(element) if element.attribute("role") == Some("doc-noteref") => {
                String::new()
            }
            Node::Element(element) => title_of(&element.children),
        })
        .collect()
}

fn take_pictures(nodes: &mut [Node]) -> Vec<Picture> {
    let mut pictures: Vec<Picture> = Vec::new();
    visit(nodes, &mut |element| {
        if element.name != "img" {
            return;
        }
        if element.attribute("alt").is_none() {
            element.set("alt", "");
        }
        let Some((media, extension, bytes)) = element.attribute("src").and_then(embedded) else {
            return;
        };
        let known = pictures.iter().find(|picture| picture.bytes == bytes);
        let name = known.map_or_else(
            || format!("images/{}.{extension}", pictures.len() + 1),
            |picture| picture.name.clone(),
        );
        element.set("src", &name);
        if pictures.iter().all(|picture| picture.name != name) {
            pictures.push(Picture { name, media, bytes });
        }
    });
    pictures
}

fn embedded(source: &str) -> Option<(&'static str, &'static str, Vec<u8>)> {
    let (media, data) = source.strip_prefix("data:")?.split_once(";base64,")?;
    let (media, extension) = match media {
        "image/png" => ("image/png", "png"),
        "image/jpeg" => ("image/jpeg", "jpg"),
        "image/gif" => ("image/gif", "gif"),
        "image/webp" => ("image/webp", "webp"),
        "image/svg+xml" => ("image/svg+xml", "svg"),
        _ => return None,
    };
    Some((media, extension, BASE64.decode(data.as_bytes()).ok()?))
}

fn notes_title(language: &str) -> &'static str {
    let language = language.split('-').next().unwrap_or_default();
    NOTES_TITLES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(language))
        .map_or("Notes", |(_, title)| title)
}

fn chapters(nodes: Vec<Node>, title: &str, end_title: &str) -> Vec<Chapter> {
    let named = |name: &str, title: String| Chapter {
        file: format!("{name}.xhtml"),
        title,
        nodes: Vec::new(),
    };
    let mut chapters = vec![named(FRONT, title.to_owned())];
    let mut endings = Vec::new();
    let mut count = 0;
    for node in nodes {
        if let Node::Element(element) = &node {
            if element.attribute("role") == Some("doc-endnotes") {
                endings.push(node);
                continue;
            }
            if element.name == CHAPTER_HEADING {
                count += 1;
                chapters.push(named(
                    &format!("chapter-{count:02}"),
                    title_of(&element.children),
                ));
            }
        }
        if let Some(chapter) = chapters.last_mut() {
            chapter.nodes.push(node);
        }
    }
    chapters.retain(|chapter| !chapter.nodes.iter().all(Node::is_blank));
    if !endings.is_empty() {
        chapters.push(Chapter {
            nodes: endings,
            ..named(NOTES, end_title.to_owned())
        });
    }
    if chapters.is_empty() {
        chapters.push(named(FRONT, title.to_owned()));
    }
    chapters
}

fn connect(chapters: &mut [Chapter]) {
    let mut places: HashMap<String, (usize, String)> = HashMap::new();
    let mut names: HashSet<String> = HashSet::new();
    let mut used = 0;
    for (number, chapter) in chapters.iter_mut().enumerate() {
        visit(&mut chapter.nodes, &mut |element| {
            if element.name == "svg" {
                return;
            }
            let id = element.attribute("id").map(str::to_owned);
            let is_heading = [CHAPTER_HEADING, SECTION_HEADING].contains(&element.name.as_str());
            if id.is_none() && !is_heading {
                return;
            }
            used += 1;
            let old = id.unwrap_or_else(|| format!("section-{used}"));
            let new = if is_xml_name(&old) && !names.contains(&old) {
                old.clone()
            } else {
                format!("place-{used}")
            };
            element.set("id", &new);
            names.insert(new.clone());
            places.insert(old, (number, new));
        });
    }
    let files: Vec<String> = chapters
        .iter()
        .map(|chapter| chapter.file.clone())
        .collect();
    for (number, chapter) in chapters.iter_mut().enumerate() {
        visit(&mut chapter.nodes, &mut |element| {
            match element.name.as_str() {
                "a" => {
                    let place = element
                        .attribute("href")
                        .and_then(|link| places.get(link.strip_prefix('#')?));
                    if let Some((target, id)) = place {
                        let file = if *target == number {
                            ""
                        } else {
                            files[*target].as_str()
                        };
                        element.set("href", &format!("{file}#{id}"));
                    }
                }
                "math" => element.set("xmlns", MATHML),
                _ => {}
            }
            if element.attribute("role") == Some("doc-endnotes") {
                mark_notes(&mut element.children);
            }
            if element.attribute("role") == Some("doc-noteref") {
                for child in &mut element.children {
                    if let Node::Element(link) = child {
                        link.set("epub:type", "noteref");
                    }
                }
            }
        });
    }
}

fn mark_notes(nodes: &mut [Node]) {
    visit(nodes, &mut |element| {
        if element.name == "li" && element.attribute("id").is_some() {
            element.set("epub:type", "footnote");
        }
    });
}

fn is_xml_name(id: &str) -> bool {
    id.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_-.".contains(character))
}

fn entry(chapter: &Chapter) -> Entry {
    let mut nodes = chapter.nodes.clone();
    let mut sections = Vec::new();
    visit(&mut nodes, &mut |element| {
        if element.name == SECTION_HEADING
            && let Some(id) = element.attribute("id")
        {
            let target = format!("{}#{id}", chapter.file);
            sections.push((title_of(&element.children), target));
        }
    });
    Entry {
        title: chapter.title.clone(),
        target: chapter.file.clone(),
        sections,
    }
}

fn contents(about: &About, entries: &[Entry]) -> String {
    let mut list = String::new();
    for entry in entries {
        let _ = write!(
            list,
            "<li><a href=\"{}\">{}</a>",
            entry.target,
            named_or(&entry.title, &about.title)
        );
        if !entry.sections.is_empty() {
            list.push_str("<ol>");
            for (title, target) in &entry.sections {
                let _ = write!(list, "<li><a href=\"{target}\">{title}</a></li>");
            }
            list.push_str("</ol>");
        }
        list.push_str("</li>");
    }
    let title = escaped(&about.title);
    document(
        &about.language,
        &title,
        &format!("<nav epub:type=\"toc\" role=\"doc-toc\"><h1>{title}</h1><ol>{list}</ol></nav>"),
    )
}

fn named_or(title: &str, other: &str) -> String {
    if title.trim().is_empty() {
        escaped(other)
    } else {
        title.to_owned()
    }
}

fn page(language: &str, title: &str, nodes: &[Node]) -> String {
    let mut body = String::new();
    write_nodes(nodes, &mut body);
    document(language, title, &body)
}

fn document(language: &str, title: &str, body: &str) -> String {
    let language = escaped(language);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n\
         <html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"{EPUB}\" \
         lang=\"{language}\" xml:lang=\"{language}\"><head><title>{title}</title>\
         <link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/></head>\
         <body>{body}</body></html>\n"
    )
}

fn package(
    about: &About,
    modified: &str,
    chapters: &[Chapter],
    pictures: &[Picture],
    cover: Option<&Picture>,
) -> String {
    let mut metadata = format!(
        "<dc:identifier id=\"book\">{}</dc:identifier><dc:title>{}</dc:title>\
         <dc:language>{}</dc:language><meta property=\"dcterms:modified\">{modified}</meta>",
        identifier(about),
        escaped(&about.title),
        escaped(&about.language),
    );
    for author in &about.authors {
        let _ = write!(metadata, "<dc:creator>{}</dc:creator>", escaped(author));
    }
    let details = &about.details;
    let subjects = details
        .subjects
        .iter()
        .map(|subject| ("subject", subject.as_str()));
    let values = [
        ("description", details.description.as_str()),
        ("publisher", &details.publisher),
        ("date", &details.published),
        ("rights", &details.rights),
    ];
    for (name, value) in values.into_iter().chain(subjects) {
        if !value.trim().is_empty() {
            let _ = write!(metadata, "<dc:{name}>{}</dc:{name}>", escaped(value));
        }
    }
    metadata.push_str(&accessibility(chapters));
    let mut manifest = String::from(
        "<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" \
         properties=\"nav\"/><item id=\"style\" href=\"style.css\" media-type=\"text/css\"/>",
    );
    if let Some(cover) = cover {
        metadata.push_str("<meta name=\"cover\" content=\"cover\"/>");
        let _ = write!(
            manifest,
            "<item id=\"cover\" href=\"{}\" media-type=\"{}\" properties=\"cover-image\"/>",
            cover.name, cover.media
        );
    }
    let mut spine = String::new();
    for (number, chapter) in chapters.iter().enumerate() {
        let properties = properties(&chapter.nodes);
        let _ = write!(
            manifest,
            "<item id=\"text-{number}\" href=\"{}\" \
             media-type=\"application/xhtml+xml\"{properties}/>",
            chapter.file
        );
        let _ = write!(spine, "<itemref idref=\"text-{number}\"/>");
    }
    for (number, picture) in pictures.iter().enumerate() {
        let _ = write!(
            manifest,
            "<item id=\"image-{number}\" href=\"{}\" media-type=\"{}\"/>",
            picture.name, picture.media
        );
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" \
         unique-identifier=\"book\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         {metadata}</metadata><manifest>{manifest}</manifest><spine>{spine}</spine></package>\n"
    )
}

fn accessibility(chapters: &[Chapter]) -> String {
    let (mut images, mut described, mut moves, mut math) = (false, true, false, false);
    for chapter in chapters {
        visit(&mut chapter.nodes.clone(), &mut |element| {
            math |= element.name == "math";
            if element.name == "img" {
                images = true;
                described &= element
                    .attribute("alt")
                    .is_some_and(|text| !text.trim().is_empty());
                moves |= element
                    .attribute("src")
                    .and_then(|source| Path::new(source).extension())
                    .is_some_and(|extension| extension == "gif");
            }
        });
    }
    let mut values = vec![("accessMode", "textual")];
    if images {
        values.push(("accessMode", "visual"));
    }
    if described {
        values.push(("accessModeSufficient", "textual"));
    }
    values.extend([
        ("accessibilityFeature", "tableOfContents"),
        ("accessibilityFeature", "structuralNavigation"),
        ("accessibilityFeature", "readingOrder"),
        ("accessibilityFeature", "displayTransformability"),
    ]);
    if images && described {
        values.push(("accessibilityFeature", "alternativeText"));
    }
    if math {
        values.push(("accessibilityFeature", "MathML"));
    }
    values.push((
        "accessibilityHazard",
        if moves { "unknown" } else { "none" },
    ));
    values
        .iter()
        .fold(String::new(), |mut text, (name, value)| {
            let _ = write!(text, "<meta property=\"schema:{name}\">{value}</meta>");
            text
        })
}

fn properties(nodes: &[Node]) -> &'static str {
    let (mut math, mut svg) = (false, false);
    visit(&mut nodes.to_vec(), &mut |element| {
        math |= element.name == "math";
        svg |= element.name == "svg";
    });
    match (math, svg) {
        (true, true) => " properties=\"mathml svg\"",
        (true, false) => " properties=\"mathml\"",
        (false, true) => " properties=\"svg\"",
        (false, false) => "",
    }
}

fn identifier(about: &About) -> String {
    if is_isbn(&about.details.ebook_isbn) {
        let digits: String = about
            .details
            .ebook_isbn
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        return format!("urn:isbn:{digits}");
    }
    let mut digest = Sha256::new();
    digest.update(&about.title);
    for author in &about.authors {
        digest.update([0]);
        digest.update(author);
    }
    let mut bytes: Vec<u8> = digest.finalize().iter().take(16).copied().collect();
    bytes[6] = bytes[6] & 0x0f | 0x80;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;
    use std::sync::Arc;

    use typst::foundations::Datetime;

    use super::*;
    use crate::fonts::Fonts;

    const BOOK: &str = "#set document(title: \"Field Notes & More\", author: (\"Ann\", \"Bob\"))\n\
        #set text(lang: \"en\")\n#outline()\n\
        = Paper <paper>\nGood _paper_.#footnote[Dry it first.] See @fig:weights.\n\
        == Weights\n#figure(table(columns: 2)[A][B], caption: [Weights]) <fig:weights>\n\
        $ x^2 $\n#image(\"dot.png\")\n#image(\"dot.png\", alt: \"A dot\")\n\
        = Ink\nAs #link(<paper>)[Paper] shows: a < b \\ c.\n#rect(width: 1cm)\n";
    const DOT: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAA\
                       AABJRU5ErkJggg==";

    fn made(text: &str) -> (HashMap<String, String>, Vec<String>, Epub) {
        made_with(text, Publication::default())
    }

    fn made_with(text: &str, details: Publication) -> (HashMap<String, String>, Vec<String>, Epub) {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("main.typ"), text).unwrap();
        std::fs::write(
            folder.path().join("dot.png"),
            BASE64.decode(DOT.as_bytes()).unwrap(),
        )
        .unwrap();
        let world = World::open(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 20),
            folder.path().to_path_buf(),
            Path::new("main.typ"),
        );
        let cover = Picture::cover(Path::new("art/Cover.PNG"), vec![1, 2]);
        let made = epub(
            &world,
            "Book",
            "2026-11-20T12:00:00Z",
            cover.as_ref(),
            details,
        )
        .unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(made.bytes.clone())).unwrap();
        let mut names = Vec::new();
        let mut files = HashMap::new();
        for index in 0..archive.len() {
            let mut file = archive.by_index(index).unwrap();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            let name = file.name().unwrap().into_owned();
            names.push(name.clone());
            files.insert(name, String::from_utf8_lossy(&bytes).into_owned());
        }
        (files, names, made)
    }

    #[test]
    fn the_styles_have_only_the_selectors_that_epubcheck_knows() {
        let (files, ..) = made("$ x^2 $");

        let style = &files["EPUB/style.css"];
        assert!(style.contains("mover[accent=\"true\"] >"));
        assert!(!style.contains("\" i]"));
    }

    #[test]
    #[ignore = "writes the EPUB file of a real book; set PRESSWORK_EPUB_PROJECT to its folder"]
    fn write_the_file_of_a_real_book() {
        let Some(root) = std::env::var_os("PRESSWORK_EPUB_PROJECT").map(std::path::PathBuf::from)
        else {
            eprintln!("Set PRESSWORK_EPUB_PROJECT to a project folder with main.typ.");
            return;
        };
        let world = World::open(
            Arc::new(Fonts::embedded()),
            crate::today(),
            root.clone(),
            Path::new("main.typ"),
        );
        let made = epub(
            &world,
            "Book",
            "2026-11-20T12:00:00Z",
            None,
            Publication::of_folder(&root),
        )
        .unwrap();
        std::fs::write(root.join("main.epub"), made.bytes).unwrap();
        eprintln!("{:#?}", made.problems);
    }

    #[test]
    fn a_book_has_one_file_for_each_chapter() {
        let (files, names, _) = made(BOOK);

        assert_eq!(
            names,
            [
                "mimetype",
                "META-INF/container.xml",
                "EPUB/book.opf",
                "EPUB/nav.xhtml",
                "EPUB/style.css",
                "EPUB/front.xhtml",
                "EPUB/chapter-01.xhtml",
                "EPUB/chapter-02.xhtml",
                "EPUB/notes.xhtml",
                "EPUB/images/1.png",
                "EPUB/images/cover.png",
            ]
        );
        assert_eq!(files["mimetype"], "application/epub+zip");
        let nav = &files["EPUB/nav.xhtml"];
        assert!(
            nav.contains("<a href=\"chapter-01.xhtml\">Paper</a><ol><li>"),
            "{nav}"
        );
        assert!(nav.contains(">Weights</a></li></ol></li>"), "{nav}");
        assert!(files["EPUB/chapter-02.xhtml"].contains("<title>Ink</title>"));
    }

    #[test]
    fn the_title_of_a_chapter_has_no_note_number_and_is_never_empty() {
        let (files, ..) = made(
            "#set document(title: \"Field Notes\")\n= Paper#footnote[Dry it.]\nText.\n\
             == Ink#footnote[Black.]\n#heading(level: 1)[]\nMore.",
        );

        let nav = &files["EPUB/nav.xhtml"];
        assert!(
            nav.contains(">Paper</a>") && nav.contains(">Ink</a>"),
            "{nav}"
        );
        assert!(files["EPUB/chapter-01.xhtml"].contains("<title>Paper</title>"));
        assert!(files["EPUB/chapter-02.xhtml"].contains("<title>Field Notes</title>"));
    }

    #[test]
    fn the_package_describes_the_book() {
        let (files, _, _) = made(BOOK);

        let package = &files["EPUB/book.opf"];
        for part in [
            "<dc:title>Field Notes &amp; More</dc:title>",
            "<dc:creator>Ann</dc:creator><dc:creator>Bob</dc:creator>",
            "<dc:language>en</dc:language>",
            "<meta property=\"dcterms:modified\">2026-11-20T12:00:00Z</meta>",
            "<dc:identifier id=\"book\">urn:uuid:",
            "href=\"chapter-01.xhtml\" media-type=\"application/xhtml+xml\" \
             properties=\"mathml\"/>",
            "href=\"images/1.png\" media-type=\"image/png\"/>",
            "href=\"images/cover.png\" media-type=\"image/png\" properties=\"cover-image\"/>",
            "<spine><itemref idref=\"text-0\"/>",
        ] {
            assert!(package.contains(part), "{part} is not in {package}");
        }
        let (again, _, _) = made(BOOK);
        assert_eq!(package, &again["EPUB/book.opf"]);
    }

    #[test]
    fn the_details_of_the_book_go_into_the_package() {
        let details = Publication {
            publisher: "Field & Press".to_owned(),
            ebook_isbn: "978-3-16-148410-0".to_owned(),
            published: "2027-03-01".to_owned(),
            subjects: vec!["Printing".to_owned(), "Paper".to_owned()],
            description: "A handbook.".to_owned(),
            rights: "© 2027 Ann".to_owned(),
            ..Publication::default()
        };

        let (files, _, _) = made_with(BOOK, details);

        let package = &files["EPUB/book.opf"];
        for part in [
            "<dc:identifier id=\"book\">urn:isbn:9783161484100</dc:identifier>",
            "<dc:publisher>Field &amp; Press</dc:publisher>",
            "<dc:date>2027-03-01</dc:date>",
            "<dc:subject>Printing</dc:subject><dc:subject>Paper</dc:subject>",
            "<dc:description>A handbook.</dc:description>",
            "<dc:rights>© 2027 Ann</dc:rights>",
        ] {
            assert!(package.contains(part), "{part} is not in {package}");
        }
    }

    #[test]
    fn the_notes_have_a_title_in_the_language_of_the_book() {
        let (files, _, _) = made("#set text(lang: \"de\")\n= Papier\nText.#footnote[Mehr.]");
        assert!(files["EPUB/notes.xhtml"].contains("<title>Anmerkungen</title>"));
        assert!(files["EPUB/nav.xhtml"].contains(">Anmerkungen</a>"));

        assert_eq!(notes_title("pt-BR"), "Notas");
        assert_eq!(notes_title("en"), "Notes");
        assert_eq!(notes_title("tlh"), "Notes");
    }

    #[test]
    fn the_package_states_how_accessible_the_book_is() {
        let property =
            |name: &str, value: &str| format!("<meta property=\"schema:{name}\">{value}</meta>");
        let (files, _, _) = made(BOOK);
        let package = &files["EPUB/book.opf"];
        for (name, value) in [
            ("accessMode", "textual"),
            ("accessMode", "visual"),
            ("accessibilityFeature", "structuralNavigation"),
            ("accessibilityFeature", "MathML"),
            ("accessibilityHazard", "none"),
        ] {
            assert!(package.contains(&property(name, value)), "{name} {value}");
        }
        assert!(!package.contains("accessModeSufficient"));
        assert!(!package.contains("alternativeText"));

        let (files, _, _) = made("= One\n#image(\"dot.png\", alt: \"A dot\")");
        let package = &files["EPUB/book.opf"];
        assert!(package.contains(&property("accessModeSufficient", "textual")));
        assert!(package.contains(&property("accessibilityFeature", "alternativeText")));
        assert!(!package.contains("MathML"));
    }

    #[test]
    fn links_go_to_the_file_of_their_target() {
        let (files, _, _) = made(BOOK);

        let first = &files["EPUB/chapter-01.xhtml"];
        assert!(first.contains("<h2 id=\"paper\">Paper</h2>"), "{first}");
        assert!(first.contains("epub:type=\"noteref\""), "{first}");
        assert!(first.contains("href=\"notes.xhtml#"), "{first}");
        assert!(!first.contains("fig:weights"), "{first}");
        assert!(files["EPUB/chapter-02.xhtml"].contains("href=\"chapter-01.xhtml#paper\""));
        assert!(files["EPUB/front.xhtml"].contains("href=\"chapter-01.xhtml#paper\""));
        assert!(files["EPUB/notes.xhtml"].contains("href=\"chapter-01.xhtml#"));
        assert!(files["EPUB/notes.xhtml"].contains("Dry it first."));
        assert!(files["EPUB/notes.xhtml"].contains("epub:type=\"footnote\""));
    }

    #[test]
    fn the_text_is_xml() {
        let (files, _, _) = made(BOOK);

        let first = &files["EPUB/chapter-01.xhtml"];
        assert!(first.contains("xmlns=\"http://www.w3.org/1998/Math/MathML\""));
        assert!(first.contains("alt=\"\""), "{first}");
        assert!(first.contains("alt=\"A dot\""), "{first}");
        assert!(first.contains("src=\"images/1.png\""), "{first}");
        let second = &files["EPUB/chapter-02.xhtml"];
        assert!(second.contains("a &lt; b<br/>"), "{second}");
        for (file, text) in &files {
            if let Some((_, body)) = text.split_once("<html") {
                for (start, _) in body.match_indices('&') {
                    let name = body[start + 1..].split_once(';').unwrap().0;
                    let is_name = |character: char| character.is_ascii_alphanumeric();
                    assert!(
                        name.trim_start_matches('#').chars().all(is_name),
                        "{name:?} in {file}"
                    );
                }
                let opened = body.matches('<').count() - body.matches("</").count();
                let closed = body.matches("</").count() + body.matches("/>").count();
                assert_eq!(opened + 1, closed, "{file}");
            }
        }
    }

    fn body(text: &str) -> String {
        let (files, ..) = made(text);
        let (_, body) = files["EPUB/front.xhtml"].split_once("<body").unwrap();
        body.to_owned()
    }

    #[test]
    fn the_text_of_each_element_with_a_place_is_in_the_book() {
        for text in [
            "#align(right)[Kent]",
            "#align(center)[A #align(right)[Kent]]",
            "#block(align(center, box[Kent]))",
            "#pad(left: 2em)[Kent]",
            "#place(top + right)[Kent]",
            "#grid(columns: 2)[A][Kent]",
            "#grid(columns: 2, grid.cell(colspan: 2)[Kent])",
            "#stack(dir: ltr)[A][Kent]",
            "#columns(2)[Kent]",
            "#layout(size => [Kent])",
            "#move(dx: 1pt)[Kent]",
            "#rotate(90deg)[Kent]",
            "#scale(50%)[Kent]",
            "#skew(ax: 3deg)[Kent]",
            "#rect[Kent]",
            "#square[Kent]",
            "#ellipse[Kent]",
            "#circle[Kent]",
            "Some #box(align(right)[Kent]) text.",
        ] {
            let (files, _, made) = made(text);

            assert!(files["EPUB/front.xhtml"].contains("Kent"), "{text}");
            assert_eq!(made.problems, [], "{text}");
        }
    }

    #[test]
    fn the_text_keeps_its_alignment() {
        for (text, html) in [
            (
                "#align(right)[Kent, _15th October_]",
                "<div style=\"text-align: right\">Kent, <em>15th October</em></div>",
            ),
            (
                "#set align(center)\nOne.",
                "<p style=\"text-align: center\">One.</p>",
            ),
            (
                "#pad(left: 2em)[Verse]",
                "<div style=\"margin-left: 2em\">Verse</div>",
            ),
            (
                "#align(center, table[A])",
                "<table style=\"margin-left: auto; margin-right: auto\">",
            ),
            (
                "#align(center, image(\"dot.png\", alt: \"A dot\"))",
                "display: block; margin-left: auto; margin-right: auto",
            ),
        ] {
            let body = body(text);

            assert!(body.contains(html), "{text}: {body}");
        }
    }

    #[test]
    fn an_aligned_title_starts_a_chapter() {
        for text in [
            "#align(center)[= Ink]\nText.",
            "#show heading: set align(center)\n= Ink\nText.",
        ] {
            let (files, ..) = made(text);

            let chapter = &files["EPUB/chapter-01.xhtml"];
            assert!(
                chapter.contains("<h2 style=\"text-align: center\"") && chapter.contains("Text."),
                "{chapter}"
            );
        }
    }

    #[test]
    fn the_description_of_a_figure_is_in_the_book() {
        let body = body("#figure([Kent], alt: \"A map\", caption: [A county])");

        assert!(body.contains("<figure aria-label=\"A map\">"), "{body}");
    }

    #[test]
    fn the_paragraphs_of_a_figure_have_no_alignment_of_their_own() {
        let body = body("#figure([Kent], caption: [A county])");

        assert!(body.contains("<p>Kent</p>"), "{body}");
    }

    #[test]
    fn a_grid_in_a_line_of_text_has_no_blocks() {
        let body = body("Some #box(grid(columns: 2)[A][Kent]) text.");

        let (_, line) = body.split_once("<p>").unwrap();
        let (line, _) = line.split_once("</p>").unwrap();
        assert!(line.contains("A Kent") && !line.contains("<div"), "{line}");
    }

    #[test]
    fn a_grid_in_a_formula_is_a_problem() {
        let (files, _, made) = made("$ a != #grid[Kent] $");

        assert!(!files["EPUB/front.xhtml"].contains("<div"));
        assert_eq!(
            made.problems[0].kind,
            ProblemKind::NotInEpub {
                element: "grid".to_owned()
            }
        );
    }

    #[test]
    fn a_wide_space_divides_two_words() {
        assert!(body("Name#h(1fr)Date").contains("Name Date"));
        assert!(body("T#h(-0.1em)eX").contains("TeX"));
    }

    #[test]
    fn a_grid_of_images_stays_in_its_figure() {
        let body = body(
            "#figure(grid(columns: 2, image(\"dot.png\", alt: \"A\"), \
             image(\"dot.png\", alt: \"B\")), caption: [Two])",
        );

        let (figure, _) = body.split_once("</figure>").unwrap();
        assert!(figure.contains("grid-template-columns: repeat(2, auto)"));
        assert_eq!(figure.matches("<img").count(), 2, "{figure}");
    }

    #[test]
    fn the_parts_without_html_are_problems() {
        let (_, _, made) = made(BOOK);

        assert_eq!(made.problems.len(), 1);
        assert_eq!(
            made.problems[0].kind,
            ProblemKind::NotInEpub {
                element: "rect".to_owned()
            }
        );
        assert!(made.problems[0].source.is_some());
    }

    #[test]
    fn a_part_that_has_an_effect_only_on_pages_is_not_a_problem() {
        for text in [
            "#set page(width: 140mm)\n= One\nText.",
            "#show heading: it => { pagebreak(weak: true); v(3cm); it }\n= One\nText.",
            "One.\n#place.flush()\n#colbreak()\nTwo.",
        ] {
            let (_, _, made) = made(text);

            assert_eq!(made.problems, [], "{text}");
        }
    }

    #[test]
    fn a_cover_must_be_an_image() {
        assert!(Picture::cover(Path::new("cover.jpeg"), Vec::new()).is_some());
        assert!(Picture::cover(Path::new("cover.pdf"), Vec::new()).is_none());
        assert!(Picture::cover(Path::new("cover"), Vec::new()).is_none());
    }

    #[test]
    fn a_short_text_is_one_file_with_the_name_of_the_profile() {
        let (files, names, _) = made("Only one line.");

        assert!(names.contains(&"EPUB/front.xhtml".to_owned()));
        assert!(!names.iter().any(|name| name.contains("chapter")));
        assert!(files["EPUB/book.opf"].contains("<dc:title>Book</dc:title>"));
        assert!(files["EPUB/nav.xhtml"].contains("<a href=\"front.xhtml\">Book</a>"));
    }

    #[test]
    fn an_error_in_the_html_stops_the_export() {
        let mut world = World::new(Arc::new(Fonts::embedded()), None);
        world.set_main_text("#unknown");

        assert!(matches!(
            epub(&world, "Book", "", None, Publication::default()),
            Err(ExportError::Failed(messages)) if messages[0].contains("unknown")
        ));
    }
}
