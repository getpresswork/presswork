use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::RemovedWikiPage;

/// Where a project or a package of an organization is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ItemState {
    #[default]
    Active,
    /// It is not in the lists, but nothing else changes.
    Archived,
    /// Nobody can use it. The server keeps it for one year.
    Deleted,
}

impl ItemState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
            Self::Deleted => "deleted",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        [Self::Active, Self::Archived, Self::Deleted]
            .into_iter()
            .find(|state| state.as_str() == text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ItemStateChange {
    pub state: ItemState,
    /// Only for a package: the versions that change. An empty list is the complete package.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<String>,
}

/// The projects, the packages, and the pages of the wiki that are not in the lists of an
/// organization.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RemovedItems {
    pub projects: Vec<RemovedProject>,
    pub packages: Vec<RemovedPackage>,
    /// The deleted pages that the person can restore.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<RemovedWikiPage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RemovedProject {
    pub id: Uuid,
    pub name: String,
    /// The project is the draft of a package.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_draft: bool,
    pub removal: Removal,
}

/// The versions of a package that left the lists at the same time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RemovedPackage {
    pub name: String,
    /// The newest version comes first.
    pub versions: Vec<String>,
    pub removal: Removal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Removal {
    pub state: ItemState,
    #[schema(value_type = String, format = DateTime)]
    pub at: Timestamp,
    pub by_name: Option<String>,
    /// The time when the server removes a deleted item for good.
    #[schema(value_type = Option<String>, format = DateTime)]
    pub until: Option<Timestamp>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_has_the_same_name_in_the_database_and_in_a_message() {
        for state in [ItemState::Active, ItemState::Archived, ItemState::Deleted] {
            assert_eq!(ItemState::parse(state.as_str()), Some(state));
            assert_eq!(serde_json::to_value(state).unwrap(), state.as_str());
        }
        assert_eq!(ItemState::parse("lost"), None);
    }

    #[test]
    fn an_older_server_sends_no_pages() {
        let items: RemovedItems = serde_json::from_str(r#"{"projects":[],"packages":[]}"#).unwrap();

        assert_eq!(items, RemovedItems::default());
    }

    #[test]
    fn a_change_without_versions_is_for_the_complete_package() {
        let change: ItemStateChange = serde_json::from_str(r#"{"state":"archived"}"#).unwrap();

        assert_eq!(change.state, ItemState::Archived);
        assert_eq!(change.versions, Vec::<String>::new());
        let sent = serde_json::to_string(&change).unwrap();
        assert_eq!(sent, r#"{"state":"archived"}"#);
    }
}
