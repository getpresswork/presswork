use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PageArea {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Annotation {
    pub id: Uuid,
    pub edition_id: Uuid,
    pub page: u32,
    pub areas: Vec<PageArea>,
    pub quote: String,
    pub note: String,
    pub shared: bool,
    pub own: bool,
    pub author_id: Option<Uuid>,
    pub author_name: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
    #[serde(default)]
    pub replies: Vec<AnnotationReply>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AnnotationReply {
    pub id: Uuid,
    /// An older server does not send it.
    #[serde(default)]
    pub author_id: Option<Uuid>,
    pub author_name: String,
    pub text: String,
    pub own: bool,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct NewAnnotation {
    pub page: u32,
    pub areas: Vec<PageArea>,
    pub quote: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub shared: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AnnotationChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<bool>,
}
