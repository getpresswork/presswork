//! The new versions of packages that a person does not want in a book (D510).

use std::path::PathBuf;

use presswork_project::{read_kept_list, write_kept};
use serde::{Deserialize, Serialize};

const FILE: &str = "closed-package-offers.json";
const KEPT: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ClosedOffer {
    /// The folder of the book.
    pub(crate) book: PathBuf,
    pub(crate) package: String,
    pub(crate) version: String,
}

/// An offer that a person closed does not come again.
#[derive(Debug, Default)]
pub(crate) struct ClosedOffers {
    file: Option<PathBuf>,
    offers: Vec<ClosedOffer>,
}

impl ClosedOffers {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let offers = file.as_deref().map_or_else(Vec::new, read_kept_list);
        Self { file, offers }
    }

    pub(crate) fn has(&self, offer: &ClosedOffer) -> bool {
        self.offers.contains(offer)
    }

    pub(crate) fn add(&mut self, offer: ClosedOffer) {
        if self.file.is_some() {
            self.offers = Self::load(self.file.clone()).offers;
        }
        if self.has(&offer) {
            return;
        }
        self.offers.insert(0, offer);
        self.offers.truncate(KEPT);
        let written = match &self.file {
            Some(file) => write_kept(file, &self.offers),
            None => Ok(()),
        };
        if let Err(error) = written {
            tracing::warn!(%error, "The closed offers were not saved");
        }
    }
}

pub(crate) fn closed_offers_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(version: &str) -> ClosedOffer {
        ClosedOffer {
            book: PathBuf::from("/books/atlas"),
            package: "letterhead".to_owned(),
            version: version.to_owned(),
        }
    }

    #[test]
    fn a_closed_offer_stays_closed_at_the_next_start_and_in_each_window() {
        let folder = tempfile::tempdir().unwrap();
        let file = Some(folder.path().join(FILE));
        let (mut first, mut second) = (
            ClosedOffers::load(file.clone()),
            ClosedOffers::load(file.clone()),
        );

        first.add(offer("1.1.0"));
        second.add(offer("1.2.0"));

        let next = ClosedOffers::load(file);
        assert!(next.has(&offer("1.1.0")) && next.has(&offer("1.2.0")));
        assert!(!next.has(&offer("1.3.0")));
    }
}
