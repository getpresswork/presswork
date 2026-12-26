use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::{Array, Dict, Name, String as PdfString};
use presswork_api::{LabelStyle, PageRange};

const MAX_DEPTH: u32 = 32;
const PDF_MARKS_START: u8 = 0x80;
const PDF_MARKS: [char; 33] = [
    '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚', '™',
    'ﬁ', 'ﬂ', 'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž', '\u{fffd}', '€',
];

pub(crate) fn label_ranges(pdf: &Pdf) -> Vec<PageRange> {
    let xref = pdf.xref();
    let Some(catalog) = xref.get::<Dict<'_>>(xref.root_id()) else {
        return Vec::new();
    };
    let Some(tree) = catalog.get::<Dict<'_>>(b"PageLabels") else {
        return Vec::new();
    };
    let mut ranges = Vec::new();
    collect(&tree, &mut ranges, 0);
    ranges.sort_by_key(|range| range.first_page);
    ranges.dedup_by_key(|range| range.first_page);
    ranges
}

fn collect(node: &Dict<'_>, ranges: &mut Vec<PageRange>, depth: u32) {
    if depth > MAX_DEPTH {
        return;
    }
    if let Some(numbers) = node.get::<Array<'_>>(b"Nums") {
        let mut items = numbers.flex_iter();
        while let (Some(index), Some(label)) = (items.next::<u32>(), items.next::<Dict<'_>>()) {
            ranges.push(range(index, &label));
        }
    }
    if let Some(kids) = node.get::<Array<'_>>(b"Kids") {
        for kid in kids.iter::<Dict<'_>>() {
            collect(&kid, ranges, depth + 1);
        }
    }
}

fn range(index: u32, label: &Dict<'_>) -> PageRange {
    let style = match label.get::<Name<'_>>(b"S").as_deref() {
        Some(b"D") => LabelStyle::Arabic,
        Some(b"R") => LabelStyle::UpperRoman,
        Some(b"r") => LabelStyle::LowerRoman,
        Some(b"A") => LabelStyle::UpperLetters,
        Some(b"a") => LabelStyle::LowerLetters,
        _ => LabelStyle::None,
    };
    PageRange {
        first_page: index.saturating_add(1),
        style,
        prefix: label
            .get::<PdfString<'_>>(b"P")
            .as_deref()
            .map_or_else(String::new, text_string),
        start: label.get::<u32>(b"St").unwrap_or(1).max(1),
    }
}

pub(crate) fn text_string(bytes: &[u8]) -> String {
    if let Some(utf16) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let (pairs, _) = utf16.as_chunks::<2>();
        let units: Vec<u16> = pairs.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
        return String::from_utf16_lossy(&units);
    }
    if let Some(utf8) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(utf8).into_owned();
    }
    bytes.iter().map(|&byte| pdf_character(byte)).collect()
}

fn pdf_character(byte: u8) -> char {
    byte.checked_sub(PDF_MARKS_START)
        .and_then(|index| PDF_MARKS.get(usize::from(index)))
        .copied()
        .unwrap_or(char::from(byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_of_a_pdf_file_keeps_its_marks_and_its_letters() {
        for (bytes, text) in [
            (
                b"The \x8DBook\x8E \x84 \xE9\xA0".as_slice(),
                "The “Book” — é€",
            ),
            (b"\xEF\xBB\xBF\xC3\xA9", "é"),
            (b"\xFE\xFF\x04\x12", "В"),
        ] {
            assert_eq!(text_string(bytes), text);
        }
    }
}
