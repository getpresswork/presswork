use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Channel {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub general: bool,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewChannel {
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_channel_survives_json() {
        let channel = Channel {
            id: Uuid::from_u128(1),
            organization_id: Uuid::from_u128(2),
            name: "proofs".to_owned(),
            general: false,
            created_at: Timestamp::UNIX_EPOCH,
        };

        let json = serde_json::to_string(&channel).unwrap();

        assert_eq!(serde_json::from_str::<Channel>(&json).unwrap(), channel);
    }
}
