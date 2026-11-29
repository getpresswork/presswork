use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationKind {
    Assigned,
    Mentioned,
    Replied,
}

impl NotificationKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Assigned => "assigned",
            Self::Mentioned => "mentioned",
            Self::Replied => "replied",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "assigned" => Some(Self::Assigned),
            "mentioned" => Some(Self::Mentioned),
            "replied" => Some(Self::Replied),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Notification {
    pub id: Uuid,
    pub kind: NotificationKind,
    pub ticket_id: Uuid,
    pub document_id: Uuid,
    pub project_id: Uuid,
    pub path: String,
    pub quote: String,
    pub actor_id: Option<Uuid>,
    pub actor_name: String,
    pub excerpt: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
    pub read: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ReadNotifications {
    pub ids: Vec<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_kinds_have_snake_case_names() {
        for (kind, name) in [
            (NotificationKind::Assigned, "assigned"),
            (NotificationKind::Mentioned, "mentioned"),
            (NotificationKind::Replied, "replied"),
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
            assert_eq!(kind.as_str(), name);
            assert_eq!(NotificationKind::parse(name), Some(kind));
        }
        assert_eq!(NotificationKind::parse("liked"), None);
    }

    #[test]
    fn a_notification_survives_json() {
        let notification = Notification {
            id: Uuid::from_u128(1),
            kind: NotificationKind::Mentioned,
            ticket_id: Uuid::from_u128(2),
            document_id: Uuid::from_u128(3),
            project_id: Uuid::from_u128(4),
            path: "chapters/one.typ".to_owned(),
            quote: "fourtwelve".to_owned(),
            actor_id: Some(Uuid::from_u128(5)),
            actor_name: "Ann".to_owned(),
            excerpt: "@Bob which number?".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
            read: false,
        };

        let json = serde_json::to_string(&notification).unwrap();

        assert_eq!(
            serde_json::from_str::<Notification>(&json).unwrap(),
            notification
        );
    }
}
