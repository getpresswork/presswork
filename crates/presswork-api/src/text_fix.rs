use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// A correction of the recognized text on a page of a library file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TextFix {
    /// The number of the page in the file. The first page is 1.
    pub page: u32,
    /// The place of the old words in the recognized text of the page, in bytes.
    pub start: u32,
    pub was: String,
    /// The same words if a person compared them with the scan.
    pub words: String,
    pub author_id: Option<Uuid>,
    pub author_name: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewTextFix {
    pub page: u32,
    pub start: u32,
    pub was: String,
    /// Without a value, the page has the recognized words again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
}
