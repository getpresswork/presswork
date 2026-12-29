use std::collections::BTreeSet;
use std::path::PathBuf;

use presswork_git::Address;
use presswork_project::{read_kept_list, write_kept};

pub(crate) const FILE: &str = "known-repositories.json";

/// The Git repositories from which this person lets Presswork get packages. A project is a
/// file from another person, so it does not start a connection to a new place by itself.
#[derive(Debug, Default)]
pub(crate) struct KnownRepositories {
    file: Option<PathBuf>,
    addresses: BTreeSet<String>,
}

impl KnownRepositories {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let addresses = file
            .as_deref()
            .map_or_else(Vec::new, read_kept_list::<String>);
        Self {
            file,
            addresses: addresses.into_iter().collect(),
        }
    }

    pub(crate) fn has(&self, address: &Address) -> bool {
        self.addresses.contains(address.as_str())
    }

    pub(crate) fn add(&mut self, address: &Address) {
        if self.file.is_some() {
            self.addresses = Self::load(self.file.clone()).addresses;
        }
        if !self.addresses.insert(address.as_str().to_owned()) {
            return;
        }
        let Some(file) = &self.file else {
            return;
        };
        if let Err(error) = write_kept(file, &self.addresses) {
            tracing::warn!(%error, "The known repositories were not saved");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_repository_stays_known_in_each_window() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("data/known.json");
        let address = |name: &str| Address::parse(&format!("https://example.org/{name}")).unwrap();
        let mut first = KnownRepositories::load(Some(file.clone()));
        let mut second = KnownRepositories::load(Some(file.clone()));

        first.add(&address("letterhead"));
        second.add(&address("tables"));

        let later = KnownRepositories::load(Some(file));
        assert!(later.has(&address("letterhead")));
        assert!(later.has(&address("tables")));
        assert!(!later.has(&address("covers")));
    }
}
