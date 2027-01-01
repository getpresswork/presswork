use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{Permission, Role};

pub const MAX_ROLE_NAME_CHARACTERS: usize = 60;

/// The switches of a role that are on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(transparent)]
pub struct Permissions(#[schema(inline)] BTreeSet<Permission>);

impl Permissions {
    /// What a member could do before an organization had roles.
    #[must_use]
    pub fn of_an_editor() -> Self {
        Self::from_iter([
            Permission::EditText,
            Permission::UseLibrary,
            Permission::UseChat,
            Permission::SeeAllProjects,
        ])
    }

    #[must_use]
    pub fn all() -> Self {
        Self::from_iter(Permission::ALL)
    }

    #[must_use]
    pub fn contains(&self, permission: Permission) -> bool {
        self.0.contains(&permission)
    }

    pub fn iter(&self) -> impl Iterator<Item = Permission> {
        self.0.iter().copied()
    }

    /// The permissions after a change. A permission in both lists is off.
    #[must_use]
    pub fn changed(&self, allow: &[Permission], refuse: &[Permission]) -> Self {
        self.iter()
            .chain(allow.iter().copied())
            .filter(|permission| !refuse.contains(permission))
            .collect()
    }
}

impl FromIterator<Permission> for Permissions {
    fn from_iter<T: IntoIterator<Item = Permission>>(permissions: T) -> Self {
        Self(
            permissions
                .into_iter()
                .filter(|permission| *permission != Permission::Unknown)
                .collect(),
        )
    }
}

/// A role that an administrator of the organization made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct OrganizationRole {
    pub id: Uuid,
    pub name: String,
    pub permissions: Permissions,
    /// A new member gets this role if the invite does not name a different one.
    pub standard: bool,
    /// The number of members with this role.
    pub members: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewRole {
    pub name: String,
    #[serde(default)]
    pub permissions: Permissions,
}

/// A change names only the switches that change. So a client does not turn off a switch that it
/// does not know.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RoleEdit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow: Vec<Permission>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refuse: Vec<Permission>,
}

/// What a person can do in an organization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rights {
    Administrator,
    Member(Permissions),
}

impl Rights {
    #[must_use]
    pub fn of(role: Role, permissions: Option<&Permissions>) -> Self {
        match role {
            Role::Administrator => Self::Administrator,
            Role::Member => Self::Member(
                permissions
                    .cloned()
                    .unwrap_or_else(Permissions::of_an_editor),
            ),
        }
    }

    #[must_use]
    pub fn contains(&self, permission: Permission) -> bool {
        match self {
            Self::Administrator => true,
            Self::Member(permissions) => permissions.contains(permission),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_permission_of_a_newer_server_is_not_in_the_list() {
        let read: Permissions =
            serde_json::from_str("[\"use_chat\", \"print_money\", \"edit_text\"]").unwrap();

        assert!(read.contains(Permission::UseChat));
        assert!(!read.contains(Permission::UseClaude));
        assert_eq!(
            read.iter()
                .filter(|permission| *permission != Permission::Unknown)
                .count(),
            2
        );
    }

    #[test]
    fn a_change_keeps_the_switches_that_it_does_not_name() {
        let editor = Permissions::of_an_editor();

        let changed = editor.changed(&[Permission::UseClaude], &[Permission::UseChat]);

        assert!(changed.contains(Permission::UseClaude));
        assert!(!changed.contains(Permission::UseChat));
        assert!(changed.contains(Permission::EditText));
    }

    #[test]
    fn a_member_of_an_older_server_has_the_permissions_of_an_editor() {
        let rights = Rights::of(Role::Member, None);

        assert!(rights.contains(Permission::EditText));
        assert!(!rights.contains(Permission::SeePrice));
        assert!(Rights::of(Role::Administrator, None).contains(Permission::SeePrice));
    }

    #[test]
    fn a_role_edit_contains_only_what_changes() {
        let edit = RoleEdit {
            allow: vec![Permission::UseLibrary],
            ..RoleEdit::default()
        };

        assert_eq!(
            serde_json::to_value(&edit).unwrap(),
            serde_json::json!({ "allow": ["use_library"] })
        );
    }
}
