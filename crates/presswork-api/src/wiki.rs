use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{Patch, Removal};

pub const MAX_PAGE_TITLE_CHARACTERS: usize = 200;

/// A page of the wiki of an organization. Its text is the live document with the same ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct WikiPage {
    pub id: Uuid,
    /// The page above. A deleted page is never here: the list names the next page above it.
    pub parent: Option<Uuid>,
    pub title: String,
    /// The number for a link, for example 12 for `#12`. Pages, tasks, and tickets have one
    /// sequence.
    pub number: i64,
    pub created_by: Option<Uuid>,
    /// The time of the last change of the text. Before the first change, it is the time when
    /// the page started.
    #[schema(value_type = String, format = DateTime)]
    pub changed_at: Timestamp,
    pub changed_by_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewWikiPage {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Uuid>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct WikiPageChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Null puts the page at the top of the tree.
    #[serde(default, skip_serializing_if = "Patch::is_keep")]
    #[schema(value_type = Option<Uuid>, nullable)]
    pub parent: Patch<Uuid>,
}

/// A page whose text has the words of a search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct WikiMatch {
    pub page: Uuid,
    /// The part of the text around the first place.
    pub excerpt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RemovedWikiPage {
    pub id: Uuid,
    pub title: String,
    pub removal: Removal,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_can_rename_a_page_without_a_move() {
        let change: WikiPageChange = serde_json::from_str(r#"{"title":"House style"}"#).unwrap();

        assert_eq!(change.title.as_deref(), Some("House style"));
        assert!(change.parent.is_keep());
    }

    #[test]
    fn a_change_to_null_moves_a_page_to_the_top() {
        let change: WikiPageChange = serde_json::from_str(r#"{"parent":null}"#).unwrap();

        assert_eq!(change.parent, Patch::Clear);
        assert_eq!(
            serde_json::to_string(&change).unwrap(),
            r#"{"parent":null}"#
        );
    }
}
