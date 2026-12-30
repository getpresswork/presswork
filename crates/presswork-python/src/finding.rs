//! What a test measured on a page, as the Python package of Presswork reports it.

use data_encoding::BASE64;
use serde::{Deserialize, Deserializer};

/// The longest side of a picture in pixels. The engine draws no larger ones.
const LONGEST_SIDE: u32 = 2_400;
/// The places of the width and the height in a PNG file.
const PNG_SIZES: [std::ops::Range<usize>; 2] = [16..20, 20..24];
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// An assertion about the pages that is false.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Finding {
    /// The name of the measurement in the Python package, for example `left`.
    pub measure: String,
    pub value: Value,
    /// The expression in the test.
    pub source: String,
    pub unit: Option<Unit>,
    #[serde(default)]
    pub digits: usize,
    /// The start of the text of the line or the paragraph.
    pub words: Option<String>,
    /// The page number that a reader sees.
    pub page: Option<String>,
    /// The words of the second line, for the space between two lines.
    pub other: Option<String>,
    pub relation: Option<Relation>,
    /// What the test wants.
    pub wanted: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Truth(bool),
    Number(f64),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Mm,
    Pt,
}

/// How the test compares the measurement with the value that it wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Relation {
    Equal,
    Different,
    More,
    AtLeast,
    Less,
    AtMost,
}

/// What a line of a test measured. A line in a loop can have different values.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LineValue {
    /// The first line is 1.
    pub line: usize,
    #[serde(flatten)]
    pub value: Measured,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Measured {
    Number {
        least: f64,
        most: f64,
        digits: usize,
        unit: Option<Unit>,
    },
    Words {
        words: Vec<String>,
    },
    /// The page numbers that a reader sees.
    Page {
        words: Vec<String>,
    },
}

/// The page that a test measured. The lengths are in points.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MeasuredPage {
    pub width: f32,
    pub height: f32,
    pub marks: Vec<Mark>,
    /// A PNG file.
    #[serde(deserialize_with = "from_base64")]
    pub picture: Vec<u8>,
}

/// A measured part of the page.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Mark {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl MeasuredPage {
    /// A test can write each event itself, so the page can have any size.
    pub(crate) fn is_usable(&self) -> bool {
        let sizes = [self.width, self.height];
        sizes.iter().all(|size| size.is_finite() && *size > 0.0)
            && self.marks.iter().all(Mark::is_finite)
            && is_small_picture(&self.picture)
    }
}

impl Mark {
    fn is_finite(&self) -> bool {
        let edges = [self.left, self.top, self.right, self.bottom];
        edges.iter().all(|edge| edge.is_finite())
    }
}

fn is_small_picture(file: &[u8]) -> bool {
    file.starts_with(PNG)
        && PNG_SIZES.into_iter().all(|place| {
            let size = file.get(place).and_then(|bytes| bytes.try_into().ok());
            size.is_some_and(|size| (1..=LONGEST_SIDE).contains(&u32::from_be_bytes(size)))
        })
}

fn from_base64<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
    let text = String::deserialize(deserializer)?;
    BASE64
        .decode(text.as_bytes())
        .map_err(serde::de::Error::custom)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn picture(width: u32, height: u32) -> Vec<u8> {
        let mut file = PNG.to_vec();
        file.extend([0, 0, 0, 13]);
        file.extend(b"IHDR");
        file.extend(width.to_be_bytes());
        file.extend(height.to_be_bytes());
        file
    }

    fn page(picture: &[u8]) -> MeasuredPage {
        serde_json::from_value(json!({
            "width": 420,
            "height": 595,
            "marks": [{ "left": 72, "top": 82, "right": 92, "bottom": 92 }],
            "picture": BASE64.encode(picture),
        }))
        .unwrap()
    }

    #[test]
    fn a_finding_has_the_measurement_and_the_wanted_value() {
        let finding: Finding = serde_json::from_value(json!({
            "measure": "left",
            "value": 25.4,
            "source": "line.left",
            "words": "Ink",
            "page": "iv",
            "relation": "at-least",
            "wanted": 30.0,
            "unit": "mm",
            "digits": 1,
        }))
        .unwrap();

        assert_eq!(finding.value, Value::Number(25.4));
        assert_eq!(finding.relation, Some(Relation::AtLeast));
        assert_eq!((finding.unit, finding.other), (Some(Unit::Mm), None));
    }

    #[test]
    fn a_value_can_be_a_text_or_a_truth() {
        let values: Vec<Value> = serde_json::from_value(json!(["Inter", false, 3])).unwrap();

        let expected = [
            Value::Text("Inter".to_owned()),
            Value::Truth(false),
            Value::Number(3.0),
        ];
        assert_eq!(values, expected);
    }

    #[test]
    fn a_page_has_its_picture_and_its_marks() {
        let page = page(&picture(840, 1190));

        assert!(page.is_usable());
        assert_eq!((page.marks.len(), page.marks[0].right), (1, 92.0));
    }

    #[test]
    fn a_picture_that_is_too_large_or_not_a_picture_is_not_usable() {
        for file in [
            picture(840, 100_000),
            picture(0, 10),
            b"GIF89a".to_vec(),
            PNG.to_vec(),
        ] {
            assert!(!page(&file).is_usable());
        }
    }

    #[test]
    fn a_page_without_a_size_is_not_usable() {
        let mut page = page(&picture(840, 1190));
        page.width = 0.0;

        assert!(!page.is_usable());
    }
}
