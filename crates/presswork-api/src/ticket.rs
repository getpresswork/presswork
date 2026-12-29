use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Patch;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TicketState {
    Open,
    Resolved,
}

impl TicketState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Resolved => "resolved",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "open" => Some(Self::Open),
            "resolved" => Some(Self::Resolved),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Anchor {
    pub start: Vec<u8>,
    pub end: Vec<u8>,
    pub quote: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Comment {
    pub id: Uuid,
    pub author_id: Option<Uuid>,
    pub author_name: String,
    pub text: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Ticket {
    pub id: Uuid,
    pub document_id: Uuid,
    pub anchor: Anchor,
    pub state: TicketState,
    pub created_by: Option<Uuid>,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: Timestamp,
    pub comments: Vec<Comment>,
    #[serde(default)]
    pub assignee: Option<Member>,
    #[serde(default)]
    pub number: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
pub struct Member {
    pub id: Uuid,
    pub name: String,
}

/// A ticket for a person, with the place of its document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AssignedTicket {
    pub organization_id: Uuid,
    pub organization_name: String,
    pub project_id: Uuid,
    pub project_name: String,
    pub path: String,
    pub ticket: Ticket,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewTicket {
    pub anchor: Anchor,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewComment {
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TicketChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<TicketState>,
    #[serde(default, skip_serializing_if = "Patch::is_keep")]
    #[schema(value_type = Option<Uuid>, nullable)]
    pub assignee_id: Patch<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticket_states_have_snake_case_names() {
        for (state, name) in [
            (TicketState::Open, "open"),
            (TicketState::Resolved, "resolved"),
        ] {
            assert_eq!(serde_json::to_value(state).unwrap(), name);
            assert_eq!(state.as_str(), name);
            assert_eq!(TicketState::parse(name), Some(state));
        }
        assert_eq!(TicketState::parse("closed"), None);
    }

    #[test]
    fn a_ticket_survives_json() {
        let ticket = Ticket {
            id: Uuid::from_u128(1),
            document_id: Uuid::from_u128(2),
            anchor: Anchor {
                start: vec![1, 2, 200],
                end: vec![3],
                quote: "fourtwelve".to_owned(),
            },
            state: TicketState::Open,
            created_by: Some(Uuid::from_u128(3)),
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            comments: vec![Comment {
                id: Uuid::from_u128(4),
                author_id: Some(Uuid::from_u128(3)),
                author_name: "Ann".to_owned(),
                text: "Which number is correct?".to_owned(),
                created_at: Timestamp::UNIX_EPOCH,
            }],
            assignee: Some(Member {
                id: Uuid::from_u128(5),
                name: "Bob".to_owned(),
            }),
            number: 12,
        };

        let json = serde_json::to_string(&ticket).unwrap();

        assert_eq!(serde_json::from_str::<Ticket>(&json).unwrap(), ticket);
        assert!(json.contains(r#""start":[1,2,200]"#), "{json}");
    }

    #[test]
    fn a_ticket_from_an_older_server_has_no_assignee() {
        let json = serde_json::json!({
            "id": Uuid::from_u128(1),
            "document_id": Uuid::from_u128(2),
            "anchor": { "start": [1], "end": [2], "quote": "four" },
            "state": "open",
            "created_by": null,
            "created_at": "2026-11-29T09:00:00Z",
            "updated_at": "2026-11-29T09:00:00Z",
            "comments": [],
        });

        let ticket: Ticket = serde_json::from_value(json).unwrap();

        assert_eq!(ticket.assignee, None);
    }

    #[test]
    fn a_ticket_change_writes_only_the_fields_it_changes() {
        let older: TicketChange = serde_json::from_str(r#"{ "state": "resolved" }"#).unwrap();
        let cleared: TicketChange = serde_json::from_str(r#"{ "assignee_id": null }"#).unwrap();

        assert_eq!(older.state, Some(TicketState::Resolved));
        assert_eq!(older.assignee_id, Patch::Keep);
        assert_eq!(cleared.state, None);
        assert_eq!(cleared.assignee_id, Patch::Clear);
        assert_eq!(
            serde_json::to_value(TicketChange {
                assignee_id: Patch::Set(Uuid::from_u128(7)),
                ..TicketChange::default()
            })
            .unwrap(),
            serde_json::json!({ "assignee_id": Uuid::from_u128(7) })
        );
    }
}
