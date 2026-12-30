use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{Permission, PermissionAnswer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationKind {
    Assigned,
    Mentioned,
    Replied,
    ChatMentioned,
    TaskAssigned,
    PermissionRequested,
    PermissionAnswered,
}

impl NotificationKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Assigned => "assigned",
            Self::Mentioned => "mentioned",
            Self::Replied => "replied",
            Self::ChatMentioned => "chat_mentioned",
            Self::TaskAssigned => "task_assigned",
            Self::PermissionRequested => "permission_requested",
            Self::PermissionAnswered => "permission_answered",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "assigned" => Some(Self::Assigned),
            "mentioned" => Some(Self::Mentioned),
            "replied" => Some(Self::Replied),
            "chat_mentioned" => Some(Self::ChatMentioned),
            "task_assigned" => Some(Self::TaskAssigned),
            "permission_requested" => Some(Self::PermissionRequested),
            "permission_answered" => Some(Self::PermissionAnswered),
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<ChatNotice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<TaskNotice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<ProofNotice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotation: Option<AnnotationNotice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<PermissionNotice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChatNotice {
    pub organization: Uuid,
    pub channel: Uuid,
    pub channel_name: String,
    pub message: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TaskNotice {
    pub organization: Uuid,
    pub project_name: String,
    pub task: Uuid,
    pub number: i64,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProofNotice {
    pub project_name: String,
    pub proof: Uuid,
    pub title: String,
    pub page: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AnnotationNotice {
    pub organization: Uuid,
    pub work: Uuid,
    pub edition: Uuid,
    pub annotation: Uuid,
    pub title: String,
    pub page: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PermissionNotice {
    pub organization: Uuid,
    pub project_name: String,
    pub request: Uuid,
    pub permission: Permission,
    /// The answer of an administrator. Without it, the request waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<PermissionAnswer>,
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
            (NotificationKind::ChatMentioned, "chat_mentioned"),
            (NotificationKind::TaskAssigned, "task_assigned"),
            (
                NotificationKind::PermissionRequested,
                "permission_requested",
            ),
            (NotificationKind::PermissionAnswered, "permission_answered"),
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
            chat: None,
            task: None,
            proof: None,
            annotation: None,
            permission: None,
        };
        let mention = Notification {
            kind: NotificationKind::ChatMentioned,
            chat: Some(ChatNotice {
                organization: Uuid::from_u128(6),
                channel: Uuid::from_u128(7),
                channel_name: "production".to_owned(),
                message: Uuid::from_u128(8),
                thread: Some(Uuid::from_u128(10)),
            }),
            ..notification.clone()
        };
        let given = Notification {
            kind: NotificationKind::TaskAssigned,
            task: Some(TaskNotice {
                organization: Uuid::from_u128(6),
                project_name: "Field Notes".to_owned(),
                task: Uuid::from_u128(9),
                number: 12,
                title: "Proof the cover".to_owned(),
            }),
            ..notification.clone()
        };

        let read = Notification {
            kind: NotificationKind::Replied,
            proof: Some(ProofNotice {
                project_name: "Field Notes".to_owned(),
                proof: Uuid::from_u128(11),
                title: "First proof".to_owned(),
                page: 3,
            }),
            ..notification.clone()
        };

        for sent in [notification, mention, given, read] {
            let json = serde_json::to_string(&sent).unwrap();
            assert_eq!(serde_json::from_str::<Notification>(&json).unwrap(), sent);
        }
    }

    #[test]
    fn a_ticket_notification_has_no_chat_field_and_no_task_field() {
        let json = serde_json::json!({
            "id": Uuid::from_u128(1),
            "kind": "assigned",
            "ticket_id": Uuid::from_u128(2),
            "document_id": Uuid::from_u128(3),
            "project_id": Uuid::from_u128(4),
            "path": "main.typ",
            "quote": "four",
            "actor_id": null,
            "actor_name": "Ann",
            "excerpt": "",
            "created_at": "2026-12-03T08:00:00Z",
            "read": false,
        });

        let notification: Notification = serde_json::from_value(json.clone()).unwrap();

        assert_eq!(notification.chat, None);
        assert_eq!(notification.task, None);
        assert_eq!(notification.proof, None);
        assert_eq!(serde_json::to_value(&notification).unwrap(), json);
    }
}
