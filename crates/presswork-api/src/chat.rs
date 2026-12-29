use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Member;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Channel {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub general: bool,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
    #[serde(default)]
    pub direct: bool,
    #[serde(default)]
    pub private: bool,
    #[serde(default)]
    pub members: Vec<Member>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewChannel {
    pub name: String,
    #[serde(default)]
    pub private: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewChannelMembers {
    pub members: Vec<Uuid>,
}

pub const MAX_CHAT_CHARACTERS: usize = 4000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewChatMessage {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewDirectChannel {
    pub members: Vec<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_channel_survives_json() {
        let channel = Channel {
            id: Uuid::from_u128(1),
            organization_id: Uuid::from_u128(2),
            name: "Bob".to_owned(),
            general: false,
            created_at: Timestamp::UNIX_EPOCH,
            direct: true,
            private: false,
            members: vec![Member {
                id: Uuid::from_u128(3),
                name: "Bob".to_owned(),
            }],
        };

        let json = serde_json::to_string(&channel).unwrap();

        assert_eq!(serde_json::from_str::<Channel>(&json).unwrap(), channel);
    }

    #[test]
    fn a_channel_from_an_older_server_is_open() {
        let json = serde_json::json!({
            "id": Uuid::from_u128(1),
            "organization_id": Uuid::from_u128(2),
            "name": "proofs",
            "general": false,
            "created_at": "2026-11-29T09:00:00Z",
        });

        let channel: Channel = serde_json::from_value(json).unwrap();

        assert!(!channel.direct);
        assert!(!channel.private);
        assert_eq!(channel.members, []);
    }

    #[test]
    fn a_new_chat_message_answers_no_message_by_default() {
        let request: NewChatMessage =
            serde_json::from_value(serde_json::json!({ "text": "Ready." })).unwrap();

        assert_eq!(request.reply_to, None);
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            serde_json::json!({ "text": "Ready." })
        );
    }

    #[test]
    fn a_new_channel_from_an_older_client_is_open() {
        let request: NewChannel =
            serde_json::from_value(serde_json::json!({ "name": "proofs" })).unwrap();

        assert!(!request.private);
    }
}
