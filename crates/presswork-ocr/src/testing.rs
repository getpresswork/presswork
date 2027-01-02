use std::fmt::Write as _;

pub enum TestPage {
    Text(String),
    /// A page with the annotations of a PDF file, for example links.
    Linked {
        content: String,
        annotations: &'static str,
    },
    Scan {
        width: f64,
        height: f64,
        columns: u32,
        rows: u32,
        pixels: Vec<u8>,
        /// The recognized words above the picture, for example from `recognized`.
        words: String,
    },
}

const COURIER: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>";
/// Each letter of Courier has this part of the font size.
const COURIER_WIDTH: f32 = 0.6;

/// Words that a text recognition puts above the picture, with their left end, baseline, width,
/// and size in points. The places start at the bottom left corner.
#[must_use]
pub fn recognized(words: &[(&str, [f32; 4])]) -> String {
    let mut content = String::from("BT 3 Tr\n");
    for (word, [x, y, width, size]) in words {
        let natural: f32 = word.chars().map(|_| COURIER_WIDTH * size).sum();
        let stretch = 100.0 * width / natural.max(1.0);
        let _ = writeln!(
            content,
            "/F2 {size:.2} Tf {stretch:.1} Tz 1 0 0 1 {x:.2} {y:.2} Tm ({} ) Tj",
            escaped(word)
        );
    }
    content.push_str("ET");
    content
}

fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
}

#[must_use]
pub fn lines(lines: &[&str]) -> String {
    let mut content = String::from("BT /F1 12 Tf 14 TL 72 770 Td\n");
    for line in lines {
        let _ = writeln!(content, "({}) Tj T*", escaped(line));
    }
    content.push_str("ET");
    content
}

#[must_use]
pub fn pdf(pages: &[String]) -> Vec<u8> {
    pdf_with_catalog(pages, "")
}

#[must_use]
pub fn pdf_about(title: &[u8], author: &[u8]) -> Vec<u8> {
    let hex = |bytes: &[u8]| {
        bytes.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02X}");
            hex
        })
    };
    let file = pdf(&[lines(&["Text."])]);
    let trailer = b"/Root 1 0 R".as_slice();
    let place = file
        .windows(trailer.len())
        .rposition(|part| part == trailer)
        .unwrap_or(file.len());
    let about = format!(
        "/Info << /Title <{}> /Author <{}> >> ",
        hex(title),
        hex(author)
    );
    [&file[..place], about.as_bytes(), &file[place..]].concat()
}

#[must_use]
pub fn pdf_with_catalog(pages: &[String], catalog: &str) -> Vec<u8> {
    let pages: Vec<TestPage> = pages.iter().cloned().map(TestPage::Text).collect();
    pdf_of(&pages, catalog)
}

fn stream(dictionary: &str, data: &[u8]) -> Vec<u8> {
    let mut object = format!("<< {dictionary} /Length {} >>\nstream\n", data.len()).into_bytes();
    object.extend_from_slice(data);
    object.extend_from_slice(b"\nendstream");
    object
}

fn text_page(id: usize, content: &str, annotations: &str) -> [Vec<u8>; 2] {
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] \
         /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R /Annots [{annotations}] >>",
        id + 1
    );
    [page.into_bytes(), stream("", content.as_bytes())]
}

#[must_use]
pub fn pdf_of(pages: &[TestPage], catalog: &str) -> Vec<u8> {
    let mut kids = Vec::new();
    let mut objects: Vec<Vec<u8>> = Vec::new();
    for page in pages {
        let id = 4 + objects.len();
        kids.push(format!("{id} 0 R"));
        match page {
            TestPage::Text(content) => objects.extend(text_page(id, content, "")),
            TestPage::Linked {
                content,
                annotations,
            } => objects.extend(text_page(id, content, annotations)),
            TestPage::Scan {
                width,
                height,
                columns,
                rows,
                pixels,
                words,
            } => {
                objects.push(
                    format!(
                        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] \
                         /Resources << /XObject << /Scan {} 0 R >> /Font << /F2 {COURIER} >> >> \
                         /Contents {} 0 R >>",
                        id + 2,
                        id + 1
                    )
                    .into_bytes(),
                );
                let content = format!("q {width} 0 0 {height} 0 0 cm /Scan Do Q\n{words}");
                objects.push(stream("", content.as_bytes()));
                objects.push(stream(
                    &format!(
                        "/Type /XObject /Subtype /Image /Width {columns} /Height {rows} \
                         /ColorSpace /DeviceGray /BitsPerComponent 8"
                    ),
                    pixels,
                ));
            }
        }
    }
    let mut all = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>").into_bytes(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            pages.len()
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ];
    all.extend(objects);
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in all.iter().enumerate() {
        offsets.push(file.len());
        file.extend(format!("{} 0 obj\n", index + 1).as_bytes());
        file.extend(object);
        file.extend(b"\nendobj\n");
    }
    let start = file.len();
    file.extend(format!("xref\n0 {}\n0000000000 65535 f \n", all.len() + 1).as_bytes());
    for offset in offsets {
        file.extend(format!("{offset:010} 00000 n \n").as_bytes());
    }
    file.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n",
            all.len() + 1
        )
        .as_bytes(),
    );
    file
}
