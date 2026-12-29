use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// The header with a UUID for a request that makes a new item. The server answers a repeated
/// request with the first answer.
pub const IDEMPOTENCY_KEY: &str = "idempotency-key";

/// The code of the answer while the first request with the same key still runs.
pub const IN_PROGRESS: &str = "in_progress";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}
