use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// A version of a Typst package that an organization keeps on its server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TeamPackage {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub authors: Vec<String>,
    pub license: Option<String>,
    pub repository: Option<String>,
    /// The oldest version of Typst that the package needs.
    pub compiler: Option<String>,
    /// The size of the archive in bytes.
    pub size: u64,
    /// The SHA-256 digest of the archive, in hexadecimal form.
    pub sha256: String,
    pub published_by_name: Option<String>,
    #[schema(value_type = String, format = DateTime)]
    pub published_at: Timestamp,
    /// An archived package is not in the lists. The books that import it still get it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_archived: bool,
}

/// A project in which a team writes the next version of a package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PackageDraft {
    /// The name of the package.
    pub package: String,
    /// The newest version whose changes the draft contains.
    pub base: String,
}
