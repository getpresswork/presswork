use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuditAction {
    InviteMade,
    InviteRevoked,
    InviteAccepted,
    RoleChanged,
    MemberRemoved,
    PermissionRequested,
    PermissionAllowed,
    PermissionRefused,
    ProjectArchived,
    ProjectDeleted,
    ProjectRestored,
    PackageArchived,
    PackageDeleted,
    PackageRestored,
    RoleMade,
    RoleEdited,
    RoleDeleted,
    ProjectAssigned,
    ProjectUnassigned,
    WikiPageDeleted,
    WikiPageRestored,
    IsbnsAdded,
    IsbnTaken,
    IsbnFreed,
    IsbnRemoved,
}

impl AuditAction {
    pub const ALL: [Self; 25] = [
        Self::InviteMade,
        Self::InviteRevoked,
        Self::InviteAccepted,
        Self::RoleChanged,
        Self::MemberRemoved,
        Self::PermissionRequested,
        Self::PermissionAllowed,
        Self::PermissionRefused,
        Self::ProjectArchived,
        Self::ProjectDeleted,
        Self::ProjectRestored,
        Self::PackageArchived,
        Self::PackageDeleted,
        Self::PackageRestored,
        Self::RoleMade,
        Self::RoleEdited,
        Self::RoleDeleted,
        Self::ProjectAssigned,
        Self::ProjectUnassigned,
        Self::WikiPageDeleted,
        Self::WikiPageRestored,
        Self::IsbnsAdded,
        Self::IsbnTaken,
        Self::IsbnFreed,
        Self::IsbnRemoved,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InviteMade => "invite_made",
            Self::InviteRevoked => "invite_revoked",
            Self::InviteAccepted => "invite_accepted",
            Self::RoleChanged => "role_changed",
            Self::MemberRemoved => "member_removed",
            Self::PermissionRequested => "permission_requested",
            Self::PermissionAllowed => "permission_allowed",
            Self::PermissionRefused => "permission_refused",
            Self::ProjectArchived => "project_archived",
            Self::ProjectDeleted => "project_deleted",
            Self::ProjectRestored => "project_restored",
            Self::PackageArchived => "package_archived",
            Self::PackageDeleted => "package_deleted",
            Self::PackageRestored => "package_restored",
            Self::RoleMade => "role_made",
            Self::RoleEdited => "role_edited",
            Self::RoleDeleted => "role_deleted",
            Self::ProjectAssigned => "project_assigned",
            Self::ProjectUnassigned => "project_unassigned",
            Self::WikiPageDeleted => "wiki_page_deleted",
            Self::WikiPageRestored => "wiki_page_restored",
            Self::IsbnsAdded => "isbns_added",
            Self::IsbnTaken => "isbn_taken",
            Self::IsbnFreed => "isbn_freed",
            Self::IsbnRemoved => "isbn_removed",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.as_str() == text)
    }

    /// The releases before 1.0.0-alpha.5 refuse a list with one of these events.
    #[must_use]
    pub fn is_about_permission(self) -> bool {
        matches!(
            self,
            Self::PermissionRequested | Self::PermissionAllowed | Self::PermissionRefused
        )
    }

    /// The releases before 1.0.0-alpha.6 refuse a list with one of these events.
    #[must_use]
    pub fn is_about_item(self) -> bool {
        matches!(
            self,
            Self::ProjectArchived
                | Self::ProjectDeleted
                | Self::ProjectRestored
                | Self::PackageArchived
                | Self::PackageDeleted
                | Self::PackageRestored
        )
    }

    /// The releases before 1.0.0-alpha.7 refuse a list with one of these events.
    #[must_use]
    pub fn is_about_role(self) -> bool {
        matches!(
            self,
            Self::RoleMade
                | Self::RoleEdited
                | Self::RoleDeleted
                | Self::ProjectAssigned
                | Self::ProjectUnassigned
        )
    }

    /// A release without the wiki refuses a list with one of these events.
    #[must_use]
    pub fn is_about_wiki(self) -> bool {
        matches!(self, Self::WikiPageDeleted | Self::WikiPageRestored)
    }

    /// A release without the list of ISBNs refuses a list with one of these events.
    #[must_use]
    pub fn is_about_isbn(self) -> bool {
        matches!(
            self,
            Self::IsbnsAdded | Self::IsbnTaken | Self::IsbnFreed | Self::IsbnRemoved
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AuditEvent {
    pub id: Uuid,
    pub action: AuditAction,
    pub actor_id: Option<Uuid>,
    pub actor_name: Option<String>,
    pub subject: String,
    pub detail: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_have_snake_case_names_that_parse_again() {
        for action in [
            AuditAction::InviteMade,
            AuditAction::InviteRevoked,
            AuditAction::InviteAccepted,
            AuditAction::RoleChanged,
            AuditAction::MemberRemoved,
            AuditAction::PermissionRequested,
            AuditAction::PermissionAllowed,
            AuditAction::PermissionRefused,
            AuditAction::ProjectArchived,
            AuditAction::ProjectDeleted,
            AuditAction::ProjectRestored,
            AuditAction::PackageArchived,
            AuditAction::PackageDeleted,
            AuditAction::PackageRestored,
            AuditAction::RoleMade,
            AuditAction::RoleEdited,
            AuditAction::RoleDeleted,
            AuditAction::ProjectAssigned,
            AuditAction::ProjectUnassigned,
        ] {
            assert_eq!(
                serde_json::to_value(action).unwrap(),
                action.as_str(),
                "{action:?}"
            );
            assert_eq!(AuditAction::parse(action.as_str()), Some(action));
        }
        assert_eq!(AuditAction::parse("deleted_everything"), None);
    }
}
