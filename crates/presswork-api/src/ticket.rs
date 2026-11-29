use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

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
pub struct TicketComment {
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
    pub comments: Vec<TicketComment>,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TicketChange {
    pub state: TicketState,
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
            comments: vec![TicketComment {
                id: Uuid::from_u128(4),
                author_id: Some(Uuid::from_u128(3)),
                author_name: "Ann".to_owned(),
                text: "Which number is correct?".to_owned(),
                created_at: Timestamp::UNIX_EPOCH,
            }],
        };

        let json = serde_json::to_string(&ticket).unwrap();

        assert_eq!(serde_json::from_str::<Ticket>(&json).unwrap(), ticket);
        assert!(json.contains(r#""start":[1,2,200]"#), "{json}");
    }
}
