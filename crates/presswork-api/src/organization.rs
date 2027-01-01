use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Session;

const REMOVED: &str = "[removed]";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Administrator,
    Member,
}

impl Role {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Administrator => "administrator",
            Self::Member => "member",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "administrator" => Some(Self::Administrator),
            "member" => Some(Self::Member),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AcceptInvite {
    pub name: String,
    pub password: String,
    pub device: String,
    /// The code of the two-factor sign-in, if the person has an account with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl fmt::Debug for AcceptInvite {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AcceptInvite")
            .field("name", &self.name)
            .field("password", &REMOVED)
            .field("device", &self.device)
            .field("code", &self.code.as_ref().map(|_| REMOVED))
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Joined {
    pub organization_id: Uuid,
    pub role: Role,
    pub token: String,
    pub session: Session,
    #[serde(default)]
    pub user_name: String,
}

impl fmt::Debug for Joined {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Joined")
            .field("organization_id", &self.organization_id)
            .field("role", &self.role)
            .field("token", &REMOVED)
            .field("session", &self.session)
            .field("user_name", &self.user_name)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewPassword {
    pub password: String,
}

impl fmt::Debug for NewPassword {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewPassword")
            .field("password", &REMOVED)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewInvite {
    pub email: String,
    pub role: Role,
    /// The role of a member. Without it, a member keeps the role, and an administrator gets the
    /// standard role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_id: Option<Uuid>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CreatedInvite {
    pub token: String,
    pub email: String,
    pub role: Role,
    #[schema(value_type = String, format = DateTime)]
    pub expires_at: Timestamp,
    #[serde(default)]
    pub emailed: bool,
}

impl fmt::Debug for CreatedInvite {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CreatedInvite")
            .field("token", &REMOVED)
            .field("email", &self.email)
            .field("role", &self.role)
            .field("expires_at", &self.expires_at)
            .field("emailed", &self.emailed)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ResetRequest {
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct OrganizationMember {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub role: Role,
    /// The role of a member that an administrator made. An administrator has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_id: Option<Uuid>,
    #[schema(value_type = String, format = DateTime)]
    pub joined_at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RoleChange {
    pub role: Role,
    /// The role of a member. Without it, a member keeps the role, and an administrator gets the
    /// standard role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PendingInvite {
    pub id: Uuid,
    pub email: String,
    pub role: Role,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_id: Option<Uuid>,
    #[schema(value_type = String, format = DateTime)]
    pub expires_at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
pub struct OrganizationOverview {
    pub members: i64,
    pub administrators: i64,
    pub invites: i64,
    pub projects: i64,
    pub documents: i64,
    pub open_tickets: i64,
    pub works: i64,
    pub files: i64,
    pub file_bytes: i64,
    pub files_in_progress: i64,
    pub files_failed: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_change_has_the_role_name() {
        let change = RoleChange {
            role: Role::Administrator,
            role_id: None,
        };

        assert_eq!(
            serde_json::to_value(change).unwrap(),
            serde_json::json!({ "role": "administrator" })
        );
    }

    #[test]
    fn roles_have_lowercase_names() {
        assert_eq!(
            serde_json::to_value(Role::Administrator).unwrap(),
            "administrator"
        );
        assert_eq!(Role::Member.as_str(), "member");
        assert_eq!(Role::parse("administrator"), Some(Role::Administrator));
        assert_eq!(Role::parse("owner"), None);
    }

    #[test]
    fn an_invite_from_an_older_server_was_not_emailed() {
        let invite: CreatedInvite = serde_json::from_value(serde_json::json!({
            "token": "pwi_a",
            "email": "bob@example.com",
            "role": "member",
            "expires_at": "2026-12-09T10:00:00Z"
        }))
        .unwrap();

        assert!(!invite.emailed);
    }

    #[test]
    fn the_debug_texts_hide_passwords_and_tokens() {
        let accept = AcceptInvite {
            name: "Bob".to_owned(),
            password: "correct horse battery".to_owned(),
            device: "Laptop".to_owned(),
            code: Some("123456".to_owned()),
        };
        let reset = NewPassword {
            password: "correct horse battery".to_owned(),
        };
        let invite = CreatedInvite {
            token: "pwi_secret".to_owned(),
            email: "bob@example.com".to_owned(),
            role: Role::Member,
            expires_at: Timestamp::UNIX_EPOCH,
            emailed: false,
        };

        for text in [
            format!("{accept:?}"),
            format!("{reset:?}"),
            format!("{invite:?}"),
        ] {
            assert!(!text.contains("correct horse battery"), "{text}");
            assert!(!text.contains("pwi_secret"), "{text}");
            assert!(!text.contains("123456"), "{text}");
        }
    }
}
