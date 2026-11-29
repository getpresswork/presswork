use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{Task, Ticket};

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
                }),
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
