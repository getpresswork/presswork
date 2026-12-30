use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// The largest picture of a table that the server takes, as base64.
pub const MAX_PICTURE_BYTES: usize = 6 * 1024 * 1024;
/// The most words of a page that go with the picture of a table.
pub const MAX_TABLE_TEXT_CHARACTERS: usize = 40_000;
/// The largest limit of one month, in cents of a US dollar.
pub const MAX_MONTHLY_LIMIT: u32 = 1_000_000;

/// Whether a person can use Claude in an organization now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClaudeAccess {
    Ready,
    /// An administrator did not permit it to the person.
    NotPermitted,
    /// The server has no key for the API.
    NoKey,
    /// The limit of the month is zero.
    Off,
    /// The organization spent the money of this month.
    LimitReached,
    /// An access of a newer version.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ClaudeState {
    pub access: ClaudeAccess,
    /// Only for administrators.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<ClaudeAccount>,
}

/// What an organization spends on Claude.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ClaudeAccount {
    /// In cents of a US dollar.
    pub monthly_limit: u32,
    /// The costs of this month, in billionths of a US dollar.
    pub spent: i64,
    pub people: Vec<ClaudePerson>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ClaudePerson {
    pub user_id: Uuid,
    pub name: String,
    /// An administrator can always use Claude.
    pub administrator: bool,
    pub permitted: bool,
    /// The tables of this month.
    pub tables: u32,
    /// The costs of this month, in billionths of a US dollar.
    pub spent: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ClaudeLimit {
    /// In cents of a US dollar. Zero turns Claude off.
    pub monthly_limit: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ClaudePermit {
    pub permitted: bool,
}

/// How carefully Claude reads a table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TableReader {
    /// A small model at a low price.
    #[default]
    Quick,
    /// The strong model, for a table that the small model did not read correctly.
    Careful,
}

/// The picture of one table from a book.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TablePicture {
    /// A PNG file as base64.
    pub picture: String,
    /// The words of the file in this area, line by line. Empty if the file has no exact text.
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub reader: TableReader,
    /// The open project, in which a person can have a permission for some days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Uuid>,
}

impl LiftState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Runs => "runs",
            Self::Done => "done",
            Self::NoTable => "no_table",
            Self::TooLong => "too_long",
            Self::Refused => "refused",
            Self::OverLimit => "over_limit",
            Self::Busy => "busy",
            Self::Account => "account",
            Self::Failed => "failed",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Self {
        [
            Self::Runs,
            Self::Done,
            Self::NoTable,
            Self::TooLong,
            Self::Refused,
            Self::OverLimit,
            Self::Busy,
            Self::Account,
        ]
        .into_iter()
        .find(|state| state.as_str() == text)
        .unwrap_or(Self::Failed)
    }
}

impl TableReader {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quick => "quick",
            Self::Careful => "careful",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Self {
        if text == Self::Careful.as_str() {
            Self::Careful
        } else {
            Self::Quick
        }
    }
}

impl std::fmt::Debug for TablePicture {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TablePicture")
            .field("picture", &self.picture.len())
            .field("text", &self.text.len())
            .field("reader", &self.reader)
            .field("project_id", &self.project_id)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct LiftedTable {
    pub id: Uuid,
    pub state: LiftState,
    pub reader: TableReader,
    /// The cost in billionths of a US dollar, after the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<TableContent>,
    /// The reader that can read the same table again, if there is a stronger one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<SecondReader>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SecondReader {
    /// The name of the model, for example `Opus`.
    pub name: String,
    /// The estimated cost in billionths of a US dollar.
    pub cost: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LiftState {
    Runs,
    Done,
    /// The picture has no table.
    NoTable,
    /// The table is too long for one answer.
    TooLong,
    /// The model refused the picture.
    Refused,
    /// The table can cost more than the rest of the money of this month.
    OverLimit,
    /// The API has too many requests, or it does not work now.
    Busy,
    /// The API did not accept the key of the server, or its account has no money.
    Account,
    #[serde(other)]
    Failed,
}

/// The content of a table, without its form in Typst.
///
/// A cell can have the marks `<b>`, `<i>`, `<sc>`, `<sup>`, and `<sub>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TableContent {
    pub caption: String,
    pub columns: Vec<ColumnSide>,
    /// The number of rows at the top with the names of the columns.
    pub header_rows: u32,
    /// Each row has a text for each column. A cell below a merged cell is empty.
    pub rows: Vec<Vec<String>>,
    pub merged: Vec<MergedCell>,
    /// The horizontal lines: 0 is above the first row, 1 is below it.
    pub lines: Vec<u32>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ColumnSide {
    #[default]
    Left,
    Center,
    Right,
}

/// A cell that is more than one column wide or more than one row high.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct MergedCell {
    pub row: u32,
    pub column: u32,
    pub down: u32,
    pub across: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_access_and_a_newer_state_do_not_break_the_answer() {
        assert_eq!(
            serde_json::from_str::<ClaudeState>(r#"{"access":"paused"}"#).unwrap(),
            ClaudeState {
                access: ClaudeAccess::Unknown,
                account: None
            }
        );
        assert_eq!(
            serde_json::from_str::<LiftState>("\"waits\"").unwrap(),
            LiftState::Failed
        );
    }

    #[test]
    fn a_state_and_a_reader_have_the_same_name_in_the_database_and_in_an_answer() {
        for state in [
            LiftState::Runs,
            LiftState::Done,
            LiftState::NoTable,
            LiftState::TooLong,
            LiftState::Refused,
            LiftState::OverLimit,
            LiftState::Busy,
            LiftState::Account,
            LiftState::Failed,
        ] {
            assert_eq!(serde_json::to_value(state).unwrap(), state.as_str());
            assert_eq!(LiftState::parse(state.as_str()), state);
        }
        for reader in [TableReader::Quick, TableReader::Careful] {
            assert_eq!(serde_json::to_value(reader).unwrap(), reader.as_str());
            assert_eq!(TableReader::parse(reader.as_str()), reader);
        }
    }

    #[test]
    fn a_log_does_not_get_the_picture_or_the_text() {
        let picture = TablePicture {
            picture: "aW5r".to_owned(),
            text: "Paper weights".to_owned(),
            reader: TableReader::Careful,
            project_id: None,
        };

        let words = format!("{picture:?}");

        assert!(
            !words.contains("aW5r") && !words.contains("Paper"),
            "{words}"
        );
        assert!(words.contains("Careful"), "{words}");
    }
}
