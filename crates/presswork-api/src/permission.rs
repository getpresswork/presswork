use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub const MAX_REASON_CHARACTERS: usize = 500;

/// A function that a role can have or not have. An administrator has all of them.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    /// Changes to the text, the files, and the revisions of a project.
    EditText,
    /// The works of the library, their files, and their notes.
    UseLibrary,
    UseChat,
    /// Without this permission, a person sees only the projects that an administrator assigned.
    SeeAllProjects,
    /// The price to print one copy of a book.
    SeePrice,
    /// The functions with Claude, which cost money.
    UseClaude,
    /// A permission of a newer version.
    #[serde(other)]
    Unknown,
}

impl Permission {
    /// The switches of a role, in the sequence of the interface.
    pub const ALL: [Self; 6] = [
        Self::SeeAllProjects,
        Self::EditText,
        Self::UseLibrary,
        Self::UseChat,
        Self::UseClaude,
        Self::SeePrice,
    ];

    /// The permissions that a person can ask for in one project.
    pub const FOR_A_PROJECT: [Self; 2] = [Self::SeePrice, Self::UseClaude];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EditText => "edit_text",
            Self::UseLibrary => "use_library",
            Self::UseChat => "use_chat",
            Self::SeeAllProjects => "see_all_projects",
            Self::SeePrice => "see_price",
            Self::UseClaude => "use_claude",
            Self::Unknown => "unknown",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|permission| permission.as_str() == text)
            .unwrap_or(Self::Unknown)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PermissionAnswer {
    Day,
    Week,
    Refused,
}

impl PermissionAnswer {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Refused => "refused",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        [Self::Day, Self::Week, Self::Refused]
            .into_iter()
            .find(|answer| answer.as_str() == text)
    }

    /// The number of days for which the answer permits the function.
    #[must_use]
    pub fn days(self) -> Option<i32> {
        match self {
            Self::Day => Some(1),
            Self::Week => Some(7),
            Self::Refused => None,
        }
    }
}

/// What a person can do with a function in one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PermissionState {
    pub permission: Permission,
    pub allowed: bool,
    /// The end of the permission. An administrator has no end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub until: Option<Timestamp>,
    /// A request waits for an administrator.
    pub requested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewPermissionRequest {
    pub permission: Permission,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PermissionDecision {
    pub answer: PermissionAnswer,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permissions_and_answers_have_names_that_parse_again() {
        for permission in Permission::ALL {
            let name = permission.as_str();
            assert_eq!(serde_json::to_value(permission).unwrap(), name);
            assert_eq!(Permission::parse(name), permission);
        }
        for answer in [
            PermissionAnswer::Day,
            PermissionAnswer::Week,
            PermissionAnswer::Refused,
        ] {
            assert_eq!(serde_json::to_value(answer).unwrap(), answer.as_str());
            assert_eq!(PermissionAnswer::parse(answer.as_str()), Some(answer));
        }
        assert_eq!(PermissionAnswer::parse("maybe"), None);
    }

    #[test]
    fn an_older_client_can_read_a_permission_of_a_newer_server() {
        let read: Permission = serde_json::from_str("\"print_money\"").unwrap();

        assert_eq!(read, Permission::Unknown);
        assert_eq!(Permission::parse("print_money"), Permission::Unknown);
    }
}
