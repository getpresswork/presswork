use std::ops::Range;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{Task, Ticket};

const MAX_DIGITS: usize = 15;

#[must_use]
pub fn numbers_in(text: &str) -> Vec<(Range<usize>, i64)> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices('#') {
        let before = text[..at].chars().next_back();
        if before.is_some_and(|character| character.is_alphanumeric() || character == '#') {
            continue;
        }
        let rest = &text[at + 1..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        let after = rest[digits..].chars().next();
        if digits == 0 || digits > MAX_DIGITS || after.is_some_and(char::is_alphanumeric) {
            continue;
        }
        if let Ok(number) = rest[..digits].parse::<i64>()
            && number > 0
        {
            found.push((at..at + 1 + digits, number));
        }
    }
    found
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceTarget {
    Ticket {
        ticket: Box<Ticket>,
        project_id: Uuid,
        path: String,
    },
    Task {
        task: Box<Task>,
        #[serde(default)]
        project_name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Backlink {
    pub ticket_id: Uuid,
    pub ticket_number: i64,
    pub document_id: Uuid,
    pub project_id: Uuid,
    pub path: String,
    pub author_name: String,
    pub excerpt: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Reference {
    pub number: i64,
    pub target: ReferenceTarget,
    pub backlinks: Vec<Backlink>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TaskState, TicketState};

    #[test]
    fn a_reference_is_a_number_after_a_free_hash_sign() {
        assert_eq!(numbers_in("Wait for #12."), [(9..12, 12)]);
        assert_eq!(numbers_in("ß #3"), [(3..5, 3)]);
        assert_eq!(numbers_in("#0 ##5 a#6 #7b #x # 8"), []);
        assert_eq!(numbers_in(&format!("#{}", "9".repeat(16))), []);
    }

    #[test]
    fn a_reference_to_a_task_and_to_a_ticket_survives_json() {
        let task = Reference {
            number: 7,
            target: ReferenceTarget::Task {
                task: Box::new(Task {
                    id: Uuid::from_u128(1),
                    project_id: Uuid::from_u128(2),
                    title: "Proof the cover".to_owned(),
                    description: String::new(),
                    state: TaskState::InProgress,
                    assignee_id: None,
                    due_date: None,
                    created_by: None,
                    created_at: Timestamp::UNIX_EPOCH,
                    updated_at: Timestamp::UNIX_EPOCH,
                    number: 7,
                    comment_count: 0,
                    checklist: None,
                }),
                project_name: "Field Notes".to_owned(),
            },
            backlinks: vec![Backlink {
                ticket_id: Uuid::from_u128(3),
                ticket_number: 12,
                document_id: Uuid::from_u128(4),
                project_id: Uuid::from_u128(2),
                path: "main.typ".to_owned(),
                author_name: "Ann".to_owned(),
                excerpt: "Wait for #7.".to_owned(),
                created_at: Timestamp::UNIX_EPOCH,
            }],
        };
        let ticket = Reference {
            number: 12,
            target: ReferenceTarget::Ticket {
                ticket: Box::new(Ticket {
                    id: Uuid::from_u128(3),
                    document_id: Uuid::from_u128(4),
                    anchor: crate::Anchor {
                        start: vec![1],
                        end: vec![2],
                        quote: "four".to_owned(),
                    },
                    state: TicketState::Open,
                    created_by: None,
                    created_at: Timestamp::UNIX_EPOCH,
                    updated_at: Timestamp::UNIX_EPOCH,
                    comments: Vec::new(),
                    assignee: None,
                    number: 12,
                }),
                project_id: Uuid::from_u128(2),
                path: "main.typ".to_owned(),
            },
            backlinks: Vec::new(),
        };

        for reference in [task, ticket] {
            let json = serde_json::to_string(&reference).unwrap();
            assert_eq!(serde_json::from_str::<Reference>(&json).unwrap(), reference);
        }
    }
}
