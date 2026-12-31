use std::path::Path;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

const TEXT_FILES: [&str; 13] = [
    "bib", "csv", "html", "json", "md", "py", "tex", "toml", "txt", "typ", "xml", "yaml", "yml",
];

/// A file that more than one person can write at the same time. The server keeps all other files
/// as they are.
#[must_use]
pub fn is_text_file(path: impl AsRef<Path>) -> bool {
    path.as_ref()
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .is_some_and(|extension| TEXT_FILES.contains(&extension.as_str()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Document {
    pub id: Uuid,
    pub project_id: Uuid,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewDocument {
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PathChange {
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProjectFile {
    pub id: Uuid,
    pub project_id: Uuid,
    pub path: String,
    pub size: u64,
    pub sha256: String,
}
