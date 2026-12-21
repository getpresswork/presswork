use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

pub const PROOF_DAYS: i32 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Proof {
    pub id: Uuid,
    pub project_id: Uuid,
    pub title: String,
    pub created_by: Option<Uuid>,
    pub created_by_name: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
    #[schema(value_type = String, format = DateTime)]
    pub expires_at: Timestamp,
    pub open: bool,
    pub page_count: i64,
    pub comment_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewProof {
    pub title: String,
    #[serde(default = "proof_days")]
    pub days: i32,
    pub pages: Vec<String>,
}

fn proof_days() -> i32 {
    PROOF_DAYS
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CreatedProof {
    pub proof: Proof,
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ProofComment {
    pub id: Uuid,
    pub page: i32,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub author_name: String,
    pub text: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_proof_without_a_time_stays_open_for_thirty_days() {
        let proof: NewProof =
            serde_json::from_str(r#"{ "title": "First proof", "pages": ["Paper"] }"#).unwrap();

        assert_eq!(proof.days, 30);
    }
}
