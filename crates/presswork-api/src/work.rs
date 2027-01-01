use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{PackageDraft, Permissions, Rights, Role};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    ToDo,
    InProgress,
    Done,
}

impl TaskState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ToDo => "to_do",
            Self::InProgress => "in_progress",
            Self::Done => "done",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "to_do" => Some(Self::ToDo),
            "in_progress" => Some(Self::InProgress),
            "done" => Some(Self::Done),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Membership {
    pub organization_id: Uuid,
    pub name: String,
    pub role: Role,
    /// The name of the role that an administrator made. An administrator has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_name: Option<String>,
    /// An older server does not give the permissions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<Permissions>,
}

impl Membership {
    #[must_use]
    pub fn rights(&self) -> Rights {
        Rights::of(self.role, self.permissions.as_ref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Project {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    /// Only for a project that is the draft of a package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<PackageDraft>,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Default,
    Serialize,
    Deserialize,
    ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Manuscript,
    Editing,
    Typesetting,
    Proofs,
    Printing,
    Published,
}

impl Stage {
    pub const ALL: [Self; 6] = [
        Self::Manuscript,
        Self::Editing,
        Self::Typesetting,
        Self::Proofs,
        Self::Printing,
        Self::Published,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manuscript => "manuscript",
            Self::Editing => "editing",
            Self::Typesetting => "typesetting",
            Self::Proofs => "proofs",
            Self::Printing => "printing",
            Self::Published => "published",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|stage| stage.as_str() == text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProjectStage {
    pub project_id: Uuid,
    pub stage: Stage,
    #[schema(value_type = Option<String>, format = Date)]
    pub due_date: Option<Date>,
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: Timestamp,
}

/// How a book stands: its stage, its tasks and tickets, and its last change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BookStatus {
    pub project_id: Uuid,
    pub stage: Stage,
    /// The date when the stage must be complete.
    #[schema(value_type = Option<String>, format = Date)]
    pub stage_due_date: Option<Date>,
    pub tasks: i64,
    pub tasks_done: i64,
    /// The open tasks with a due date before today.
    pub tasks_late: i64,
    /// The open task with the earliest due date.
    pub next_task: Option<NextTask>,
    pub open_tickets: i64,
    #[schema(value_type = Option<String>, format = DateTime)]
    pub changed_at: Option<Timestamp>,
    pub changed_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NextTask {
    pub id: Uuid,
    pub title: String,
    #[schema(value_type = String, format = Date)]
    pub due_date: Date,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StageChange {
    pub stage: Stage,
    #[schema(value_type = Option<String>, format = Date)]
    pub due_date: Option<Date>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewProject {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProjectChange {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Task {
    pub id: Uuid,
    pub project_id: Uuid,
    pub title: String,
    pub description: String,
    pub state: TaskState,
    pub assignee_id: Option<Uuid>,
    #[schema(value_type = Option<String>, format = Date)]
    pub due_date: Option<Date>,
    pub created_by: Option<Uuid>,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: Timestamp,
    #[serde(default)]
    pub number: i64,
    #[serde(default)]
    pub comment_count: i64,
    /// A server without checklists does not send this list.
    #[serde(default)]
    pub checklist: Option<Vec<ChecklistItem>>,
}

/// One small step of a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChecklistItem {
    pub id: Uuid,
    pub text: String,
    /// The person who completed the item, if the server still has this person.
    pub done_by: Option<Uuid>,
    /// The time when a person completed the item. An open item has no time.
    #[schema(value_type = Option<String>, format = DateTime)]
    pub done_at: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewChecklistItem {
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChecklistItemChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AssignedTask {
    pub organization_id: Uuid,
    pub organization_name: String,
    pub project_name: String,
    pub task: Task,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewTask {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub assignee_id: Option<Uuid>,
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_date: Option<Date>,
    /// The texts of the checklist items.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checklist: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TaskChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<TaskState>,
    #[serde(default, skip_serializing_if = "Patch::is_keep")]
    #[schema(value_type = Option<Uuid>, nullable)]
    pub assignee_id: Patch<Uuid>,
    #[serde(default, skip_serializing_if = "Patch::is_keep")]
    #[schema(value_type = Option<String>, format = Date, nullable)]
    pub due_date: Patch<Date>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Patch<T> {
    #[default]
    Keep,
    Clear,
    Set(T),
}

impl<T> Patch<T> {
    #[must_use]
    pub fn is_keep(&self) -> bool {
        matches!(self, Self::Keep)
    }

    pub fn map<U>(self, change: impl FnOnce(T) -> U) -> Patch<U> {
        match self {
            Self::Keep => Patch::Keep,
            Self::Clear => Patch::Clear,
            Self::Set(value) => Patch::Set(change(value)),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Patch<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match Option::<T>::deserialize(deserializer)? {
            Some(value) => Self::Set(value),
            None => Self::Clear,
        })
    }
}

impl<T: Serialize> Serialize for Patch<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Set(value) => value.serialize(serializer),
            Self::Keep | Self::Clear => serializer.serialize_none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_of_an_older_server_has_no_checklist() {
        let id = Uuid::from_u128(1);
        let old = serde_json::json!({
            "id": id, "project_id": id, "title": "Proof the cover", "description": "",
            "state": "to_do", "assignee_id": null, "due_date": null, "created_by": null,
            "created_at": "2026-11-20T10:00:00Z", "updated_at": "2026-11-20T10:00:00Z",
            "number": 3, "comment_count": 0
        });

        let task: Task = serde_json::from_value(old).unwrap();

        assert_eq!(task.checklist, None);
    }

    #[test]
    fn task_states_have_snake_case_names() {
        for (state, name) in [
            (TaskState::ToDo, "to_do"),
            (TaskState::InProgress, "in_progress"),
            (TaskState::Done, "done"),
        ] {
            assert_eq!(serde_json::to_value(state).unwrap(), name);
            assert_eq!(state.as_str(), name);
            assert_eq!(TaskState::parse(name), Some(state));
        }
        assert_eq!(TaskState::parse("closed"), None);
    }

    #[test]
    fn a_task_change_tells_an_absent_field_from_a_cleared_field() {
        let id = Uuid::nil();

        let absent: TaskChange = serde_json::from_str("{}").unwrap();
        let cleared: TaskChange =
            serde_json::from_str(r#"{ "assignee_id": null, "due_date": null }"#).unwrap();
        let set: TaskChange = serde_json::from_str(&format!(
            r#"{{ "assignee_id": "{id}", "due_date": "2026-11-23" }}"#
        ))
        .unwrap();

        assert_eq!(absent.assignee_id, Patch::Keep);
        assert_eq!(absent.due_date, Patch::Keep);
        assert_eq!(cleared.assignee_id, Patch::Clear);
        assert_eq!(cleared.due_date, Patch::Clear);
        assert_eq!(set.assignee_id, Patch::Set(id));
        assert_eq!(set.due_date, Patch::Set(jiff::civil::date(2026, 11, 23)));
    }

    #[test]
    fn a_task_of_an_older_server_has_no_comments() {
        let task: Task = serde_json::from_value(serde_json::json!({
            "id": Uuid::nil(),
            "project_id": Uuid::nil(),
            "title": "Proof the cover",
            "description": "",
            "state": "to_do",
            "assignee_id": null,
            "due_date": null,
            "created_by": null,
            "created_at": "2026-12-18T08:00:00Z",
            "updated_at": "2026-12-18T08:00:00Z",
            "number": 7,
        }))
        .unwrap();

        assert_eq!(task.comment_count, 0);
    }

    #[test]
    fn a_patch_changes_only_a_set_value() {
        assert_eq!(Patch::Set(2).map(|value| value * 10), Patch::Set(20));
        assert_eq!(Patch::<i32>::Clear.map(|value| value * 10), Patch::Clear);
        assert_eq!(Patch::<i32>::Keep.map(|value| value * 10), Patch::Keep);
    }

    #[test]
    fn a_task_change_writes_only_the_fields_it_changes() {
        let change = TaskChange {
            state: Some(TaskState::Done),
            assignee_id: Patch::Clear,
            ..TaskChange::default()
        };

        assert_eq!(
            serde_json::to_value(&change).unwrap(),
            serde_json::json!({ "state": "done", "assignee_id": null })
        );
    }
}
