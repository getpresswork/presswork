//! The titles of the pages of the wiki, for the links such as `#12` in other texts (D526).

use std::sync::Arc;

use presswork_api::WikiPage;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PageTitle {
    pub(crate) page: Uuid,
    pub(crate) number: i64,
    pub(crate) title: String,
}

/// One list for the chat, the tasks, and the tickets. A copy of it costs nothing.
#[derive(Debug, Clone, Default)]
pub(crate) struct PageTitles(Arc<[PageTitle]>);

impl PageTitles {
    /// The pages in the order of their titles.
    pub(crate) fn of(pages: &[WikiPage]) -> Self {
        let mut titles: Vec<PageTitle> = pages
            .iter()
            .map(|page| PageTitle {
                page: page.id,
                number: page.number,
                title: page.title.clone(),
            })
            .collect();
        titles.sort_by_cached_key(|page| (page.title.to_lowercase(), page.number));
        Self(titles.into())
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &PageTitle> {
        self.0.iter()
    }

    pub(crate) fn with_number(&self, number: i64) -> Option<&PageTitle> {
        self.iter().find(|page| page.number == number)
    }

    pub(crate) fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }

    /// The words of a link: a page shows its title, and all other numbers stay as they are.
    pub(crate) fn link_text(&self, number: i64) -> String {
        match self.with_number(number) {
            Some(page) => format!("#{number} {}", page.title),
            None => format!("#{number}"),
        }
    }
}

#[cfg(test)]
pub(crate) fn titles(pages: &[(i64, &str)]) -> PageTitles {
    let titles = pages.iter().map(|(number, title)| PageTitle {
        page: Uuid::from_u128(u128::from(number.unsigned_abs())),
        number: *number,
        title: (*title).to_owned(),
    });
    PageTitles(titles.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_to_a_page_has_its_title() {
        let titles = titles(&[(12, "House rules")]);

        assert_eq!(titles.link_text(12), "#12 House rules");
        assert_eq!(titles.link_text(7), "#7");
    }
}
