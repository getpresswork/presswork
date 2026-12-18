use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::CreatedInvite;

const REMOVED: &str = "[removed]";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Me {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub server_admin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_email: Option<SummaryEmail>,
    #[serde(default)]
    pub two_factor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SummaryEmail {
    Off,
    #[default]
    Daily,
    Weekly,
}

impl SummaryEmail {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => Some(Self::Off),
            "daily" => Some(Self::Daily),
            "weekly" => Some(Self::Weekly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct MeChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_email: Option<SummaryEmail>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
pub struct JobCounts {
    pub queued: i64,
    pub running: i64,
    pub failed: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BackupFile {
    pub name: String,
    pub bytes: u64,
    #[schema(value_type = String, format = DateTime)]
    pub modified_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BackupState {
    pub folder: String,
    pub time: String,
    pub keep: u32,
    pub files: u32,
    pub last: Option<BackupFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offsite: Option<OffsiteState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct OffsiteState {
    pub bucket: String,
    pub last: Option<BackupFile>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ServerOverview {
    pub version: String,
    pub database_version: i64,
    #[schema(value_type = String, format = DateTime)]
    pub started_at: Timestamp,
    pub organizations: i64,
    pub users: i64,
    pub server_admins: i64,
    pub active_sessions: i64,
    pub library_files: i64,
    pub library_bytes: i64,
    pub jobs: JobCounts,
    pub backups: Option<BackupState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ServerOrganization {
    pub id: Uuid,
    pub name: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
    pub members: i64,
    pub projects: i64,
    pub file_bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewOrganization {
    pub name: String,
    pub administrator: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CreatedOrganization {
    pub id: Uuid,
    pub name: String,
    pub invite: CreatedInvite,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ServerUser {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
    pub organizations: i64,
    pub server_admin: bool,
    #[schema(value_type = Option<String>, format = DateTime)]
    pub last_seen: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ServerRoleChange {
    pub server_admin: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ResetLink {
    pub token: String,
    pub email: String,
    #[schema(value_type = String, format = DateTime)]
    pub expires_at: Timestamp,
    #[serde(default)]
    pub emailed: bool,
}

impl fmt::Debug for ResetLink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ResetLink")
            .field("token", &REMOVED)
            .field("email", &self.email)
            .field("expires_at", &self.expires_at)
            .field("emailed", &self.emailed)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct FailedJob {
    pub id: Uuid,
    pub kind: String,
    pub attempts: i32,
    pub last_error: Option<String>,
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_debug_text_of_a_reset_link_hides_the_token() {
        let link = ResetLink {
            token: "pwr_secret".to_owned(),
            email: "ann@example.com".to_owned(),
            expires_at: Timestamp::UNIX_EPOCH,
            emailed: false,
        };

        let text = format!("{link:?}");

        assert!(!text.contains("pwr_secret"), "{text}");
        assert!(text.contains("ann@example.com"), "{text}");
    }

    #[test]
    fn the_summary_email_setting_is_optional_for_older_servers() {
        let old: Me = serde_json::from_value(serde_json::json!({
            "id": Uuid::nil(),
            "name": "Ann",
            "email": "ann@example.com",
            "server_admin": false,
        }))
        .unwrap();
        let change: MeChange =
            serde_json::from_value(serde_json::json!({ "summary_email": "weekly" })).unwrap();

        assert_eq!(old.summary_email, None);
        assert_eq!(change.summary_email, Some(SummaryEmail::Weekly));
        assert_eq!(MeChange::default().summary_email, None);
        for setting in [SummaryEmail::Off, SummaryEmail::Daily, SummaryEmail::Weekly] {
            assert_eq!(SummaryEmail::parse(setting.as_str()), Some(setting));
            assert_eq!(
                serde_json::to_value(setting).unwrap(),
                serde_json::json!(setting.as_str())
            );
        }
        assert_eq!(SummaryEmail::default(), SummaryEmail::Daily);
        assert_eq!(SummaryEmail::parse("hourly"), None);
    }

    #[test]
    fn an_overview_without_backups_has_null_backups() {
        let overview = ServerOverview {
            version: "0.3.0".to_owned(),
            database_version: 21,
            started_at: Timestamp::UNIX_EPOCH,
            organizations: 1,
            users: 2,
            server_admins: 1,
            active_sessions: 2,
            library_files: 0,
            library_bytes: 0,
            jobs: JobCounts::default(),
            backups: None,
        };

        let json = serde_json::to_value(&overview).unwrap();

        assert_eq!(json["backups"], serde_json::Value::Null);
        assert_eq!(json["jobs"]["failed"], 0);
    }
}
