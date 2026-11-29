use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Revision {
    pub id: Uuid,
    pub project_id: Uuid,
    pub message: String,
    pub created_by: Option<Uuid>,
    pub author_name: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewRevision {
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RevisionText {
    pub revision_id: Uuid,
    pub document_id: Uuid,
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revision_survives_json() {
        let revision = Revision {
            id: Uuid::from_u128(1),
            project_id: Uuid::from_u128(2),
            message: "First proofs".to_owned(),
            created_by: None,
            author_name: "Ann".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
        };

        let json = serde_json::to_string(&revision).unwrap();

        assert_eq!(serde_json::from_str::<Revision>(&json).unwrap(), revision);
    }
}
