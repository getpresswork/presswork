//! The order of the pages: each page below the page that it belongs to, by title.

use std::collections::{HashMap, HashSet};

use presswork_api::WikiPage;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Row<'a> {
    pub(super) page: &'a WikiPage,
    pub(super) depth: u16,
    pub(super) has_below: bool,
    pub(super) is_open: bool,
}

type Below<'a> = HashMap<Option<Uuid>, Vec<&'a WikiPage>>;

/// The rows from the top. Pages below a closed page do not show.
pub(super) fn rows(pages: &[WikiPage], open: impl Fn(Uuid) -> bool) -> Vec<Row<'_>> {
    let below = below(pages);
    let mut rows = Vec::new();
    let mut waiting: Vec<(&WikiPage, u16)> = Vec::new();
    let under = |page: Option<Uuid>| below.get(&page).map_or(&[][..], Vec::as_slice);
    waiting.extend(under(None).iter().rev().map(|page| (*page, 0)));
    while let Some((page, depth)) = waiting.pop() {
        let pages_below = under(Some(page.id));
        let has_below = !pages_below.is_empty();
        let is_open = has_below && open(page.id);
        rows.push(Row {
            page,
            depth,
            has_below,
            is_open,
        });
        if is_open {
            waiting.extend(pages_below.iter().rev().map(|page| (*page, depth + 1)));
        }
    }
    rows
}

fn below(pages: &[WikiPage]) -> Below<'_> {
    let known: HashSet<Uuid> = pages.iter().map(|page| page.id).collect();
    let mut below = Below::new();
    for page in pages {
        let parent = page.parent.filter(|parent| known.contains(parent));
        below.entry(parent).or_default().push(page);
    }
    for pages in below.values_mut() {
        pages.sort_by_cached_key(|page| (page.title.to_lowercase(), page.id));
    }
    below
}

/// The pages above a page, from the nearest one.
pub(super) fn above(pages: &[WikiPage], page: Uuid) -> Vec<&WikiPage> {
    let known: HashMap<Uuid, &WikiPage> = pages.iter().map(|page| (page.id, page)).collect();
    let mut above: Vec<&WikiPage> = Vec::new();
    let mut at = known.get(&page).and_then(|page| page.parent);
    while let Some(page) = at.and_then(|id| known.get(&id)) {
        if above.len() > pages.len() {
            break;
        }
        above.push(page);
        at = page.parent;
    }
    above
}

/// Returns `true` if the page can be below `parent`: a page cannot be below itself.
pub(super) fn can_be_below(pages: &[WikiPage], page: Uuid, parent: Option<Uuid>) -> bool {
    parent.is_none_or(|parent| {
        parent != page && above(pages, parent).iter().all(|above| above.id != page)
    })
}

/// The places for a page: each page that is not below it, with the names of the pages above.
pub(super) fn places(pages: &[WikiPage], moved: Uuid) -> Vec<(Uuid, String)> {
    let mut places = Vec::new();
    let mut above: Vec<&str> = Vec::new();
    let mut skipped: Option<u16> = None;
    for row in rows(pages, |_| true) {
        if skipped.is_some_and(|depth| row.depth > depth) {
            continue;
        }
        skipped = (row.page.id == moved).then_some(row.depth);
        if skipped.is_some() {
            continue;
        }
        above.truncate(usize::from(row.depth));
        above.push(&row.page.title);
        places.push((row.page.id, above.join(" / ")));
    }
    places
}

#[cfg(test)]
mod tests {
    use super::super::tests::page;
    use super::*;

    fn pages() -> Vec<WikiPage> {
        vec![
            page(1, None, "Printers"),
            page(2, Some(1), "Send a file"),
            page(3, None, "house rules"),
            page(4, Some(1), "Paper"),
            page(5, Some(4), "Weights"),
        ]
    }

    fn titles<'a>(rows: &[Row<'a>]) -> Vec<(&'a str, u16)> {
        rows.iter()
            .map(|row| (row.page.title.as_str(), row.depth))
            .collect()
    }

    #[test]
    fn the_pages_are_in_the_order_of_their_titles() {
        let pages = pages();

        let rows = rows(&pages, |_| true);

        assert_eq!(
            titles(&rows),
            [
                ("house rules", 0),
                ("Printers", 0),
                ("Paper", 1),
                ("Weights", 2),
                ("Send a file", 1),
            ]
        );
    }

    #[test]
    fn a_closed_page_hides_the_pages_below_it() {
        let pages = pages();

        let rows = rows(&pages, |page| page == Uuid::from_u128(1));

        assert_eq!(titles(&rows).len(), 4);
        assert!(rows[2].has_below && !rows[2].is_open);
        assert!(!rows[3].has_below);
    }

    #[test]
    fn a_page_below_an_unknown_page_is_at_the_top() {
        let pages = [page(2, Some(9), "Send a file")];

        assert_eq!(titles(&rows(&pages, |_| true)), [("Send a file", 0)]);
    }

    #[test]
    fn a_page_cannot_be_below_itself() {
        let pages = pages();
        let can = |page, parent: Option<u128>| {
            can_be_below(&pages, Uuid::from_u128(page), parent.map(Uuid::from_u128))
        };

        assert!(!can(1, Some(1)));
        assert!(!can(1, Some(5)));
        assert!(can(1, Some(3)));
        assert!(can(5, Some(1)));
        assert!(can(5, None));
    }

    #[test]
    fn a_page_can_go_to_each_place_that_is_not_below_it() {
        let names = |moved| {
            let places = places(&pages(), Uuid::from_u128(moved));
            places.into_iter().map(|(_, name)| name).collect::<Vec<_>>()
        };

        assert_eq!(
            names(4),
            ["house rules", "Printers", "Printers / Send a file"]
        );
        assert_eq!(names(1), ["house rules"]);
    }
}
