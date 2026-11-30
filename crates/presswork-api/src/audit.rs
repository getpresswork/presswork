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
}

impl AuditAction {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InviteMade => "invite_made",
            Self::InviteRevoked => "invite_revoked",
            Self::InviteAccepted => "invite_accepted",
            Self::RoleChanged => "role_changed",
            Self::MemberRemoved => "member_removed",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        [
            Self::InviteMade,
            Self::InviteRevoked,
            Self::InviteAccepted,
            Self::RoleChanged,
            Self::MemberRemoved,
        ]
        .into_iter()
        .find(|action| action.as_str() == text)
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
