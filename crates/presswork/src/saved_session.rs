use std::fmt;
use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error};
use serde::{Deserialize, Serialize};

const SERVICE: &str = crate::APPLICATION_ID;
const ACCOUNT: &str = "server-session";

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedSession {
    pub(crate) server: String,
    pub(crate) token: String,
    pub(crate) user_name: String,
}

impl fmt::Debug for SavedSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SavedSession")
            .field("server", &self.server)
            .field("token", &"[removed]")
            .field("user_name", &self.user_name)
            .finish()
    }
}

pub(crate) trait SessionStore: Send + Sync {
    fn load(&self) -> Option<SavedSession>;
    fn save(&self, session: &SavedSession);
    fn forget(&self);
}

pub(crate) type Sessions = Arc<dyn SessionStore>;

struct Nowhere;

impl SessionStore for Nowhere {
    fn load(&self) -> Option<SavedSession> {
        None
    }

    fn save(&self, _: &SavedSession) {}

    fn forget(&self) {}
}

pub(crate) fn nowhere() -> Sessions {
    Arc::new(Nowhere)
}

pub(crate) fn system() -> Sessions {
    match system_store() {
        Ok(store) => Arc::new(Keyring {
            store,
            account: ACCOUNT,
        }),
        Err(error) => {
            tracing::warn!(%error, "The credential store is not available");
            nowhere()
        }
    }
}

#[cfg(windows)]
fn system_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(windows_native_keyring_store::Store::new()?)
}

#[cfg(target_os = "macos")]
fn system_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(apple_native_keyring_store::keychain::Store::new()?)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn system_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(zbus_secret_service_keyring_store::Store::new()?)
}

struct Keyring {
    store: Arc<CredentialStore>,
    account: &'static str,
}

impl Keyring {
    fn entry(&self) -> Option<Entry> {
        Entry::new_in_store(&self.store, SERVICE, self.account)
            .inspect_err(|error| tracing::warn!(%error, "The credential entry is not available"))
            .ok()
    }
}

impl SessionStore for Keyring {
    fn load(&self) -> Option<SavedSession> {
        match self.entry()?.get_password() {
            Ok(text) => decode(&text),
            Err(Error::NoEntry) => None,
            Err(error) => {
                tracing::warn!(%error, "The saved session was not read");
                None
            }
        }
    }

    fn save(&self, session: &SavedSession) {
        if let Some(entry) = self.entry()
            && let Err(error) = entry.set_password(&encode(session))
        {
            tracing::warn!(%error, "The session was not saved");
        }
    }

    fn forget(&self) {
        if let Some(entry) = self.entry()
            && let Err(error) = entry.delete_credential()
            && !matches!(error, Error::NoEntry)
        {
            tracing::warn!(%error, "The saved session was not removed");
        }
    }
}

fn encode(session: &SavedSession) -> String {
    serde_json::to_string(session).unwrap_or_default()
}

fn decode(text: &str) -> Option<SavedSession> {
    serde_json::from_str(text)
        .inspect_err(|error| tracing::warn!(%error, "The saved session is not valid"))
        .ok()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    pub(crate) struct Memory(pub(crate) Mutex<Option<SavedSession>>);

    impl SessionStore for Memory {
        fn load(&self) -> Option<SavedSession> {
            self.0.lock().unwrap().clone()
        }

        fn save(&self, session: &SavedSession) {
            *self.0.lock().unwrap() = Some(session.clone());
        }

        fn forget(&self) {
            *self.0.lock().unwrap() = None;
        }
    }

    pub(crate) fn ann() -> SavedSession {
        SavedSession {
            server: "https://press.example.com".to_owned(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    #[test]
    fn a_saved_session_survives_the_text_form() {
        assert_eq!(decode(&encode(&ann())), Some(ann()));
    }

    #[test]
    fn a_text_that_is_not_a_session_gives_nothing() {
        assert_eq!(decode("pws_ann"), None);
        assert_eq!(decode(r#"{"server":"https://press.example.com"}"#), None);
    }

    #[test]
    fn the_debug_text_hides_the_token() {
        let text = format!("{:?}", ann());

        assert!(text.contains("press.example.com"), "{text}");
        assert!(!text.contains("pws_ann"), "{text}");
    }

    #[test]
    fn nowhere_keeps_nothing() {
        let store = nowhere();

        store.save(&ann());

        assert_eq!(store.load(), None);
    }

    #[test]
    #[ignore = "writes a test entry to the credential store of this computer"]
    fn the_system_store_keeps_and_forgets_a_session() {
        let store = Keyring {
            store: system_store().unwrap(),
            account: "presswork-test-session",
        };

        store.save(&ann());
        let loaded = store.load();
        store.forget();

        assert_eq!(loaded, Some(ann()));
        assert_eq!(store.load(), None);
        store.forget();
    }
}
