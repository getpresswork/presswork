use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// The largest number of ISBNs in the list of an organization.
pub const MAX_ISBNS: usize = 10_000;
pub const MAX_ISBN_LIST_BYTES: usize = 1024 * 1024;
pub const MAX_ISBN_TITLE: usize = 300;

/// Each form of a book has its own ISBN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum IsbnForm {
    Print,
    Ebook,
}

impl IsbnForm {
    pub const ALL: [Self; 2] = [Self::Print, Self::Ebook];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Print => "print",
            Self::Ebook => "ebook",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|form| form.as_str() == text)
    }
}

/// One ISBN of an organization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ListedIsbn {
    /// The 13 digits.
    pub digits: String,
    /// The number with the hyphens of its source.
    pub number: String,
    /// Nothing if the number is free.
    pub book: Option<IsbnBook>,
}

/// The book that has a number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct IsbnBook {
    pub title: String,
    pub form: IsbnForm,
    /// Nothing for a book outside Presswork, and for a project that is deleted for good.
    pub project_id: Option<Uuid>,
    pub person_id: Option<Uuid>,
    pub person_name: String,
    #[schema(value_type = String, format = DateTime)]
    pub taken_at: Timestamp,
}

/// A part of the numbers of an organization, with the counts of all of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct IsbnList {
    /// With a search, only the numbers that agree with it count.
    pub free: u32,
    pub taken: u32,
    pub isbns: Vec<ListedIsbn>,
    /// The list has more numbers after this part.
    pub more: bool,
}

/// A list of an ISBN agency, or the first digits that the agency assigned to the publisher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewIsbns {
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AddedIsbns {
    pub added: u32,
    /// The numbers of the text that the organization already had.
    pub known: u32,
}

/// The book outside Presswork that has a number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct IsbnMark {
    pub title: String,
    pub form: IsbnForm,
}

/// The numbers of one project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProjectIsbns {
    /// The count of the free numbers of the organization.
    pub free: u32,
    pub isbns: Vec<ListedIsbn>,
}

/// The request of a book for a number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TakeIsbn {
    pub form: IsbnForm,
    /// The number that the book has now. A book that took a number and did not use it gets the
    /// same one again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
    /// This number, and not the next free one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_form_has_its_own_word() {
        for form in IsbnForm::ALL {
            assert_eq!(IsbnForm::parse(form.as_str()), Some(form));
            assert_eq!(
                serde_json::to_value(form).unwrap(),
                serde_json::json!(form.as_str())
            );
        }
        assert_eq!(IsbnForm::parse("audio"), None);
    }

    #[test]
    fn a_request_needs_only_the_form() {
        let request: TakeIsbn = serde_json::from_str(r#"{"form":"print"}"#).unwrap();

        assert_eq!(request.form, IsbnForm::Print);
        assert_eq!((request.current, request.number), (None, None));
    }
}
