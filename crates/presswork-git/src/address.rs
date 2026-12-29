use std::fmt;

/// The address of a Git repository on another computer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Address(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddressError {
    #[error("the address of a Git repository starts with https:// or ssh://")]
    Protocol,
    #[error("the address of the Git repository is not correct")]
    Form,
    #[error("the address of the Git repository has a password in it")]
    Password,
}

impl Address {
    /// Accepts `https://host/path`, `ssh://user@host/path`, and `user@host:path`.
    pub fn parse(text: &str) -> Result<Self, AddressError> {
        let text = text.trim();
        if text
            .chars()
            .any(|letter| letter.is_whitespace() || letter.is_control())
        {
            return Err(AddressError::Form);
        }
        let (user, host, path) = if let Some(rest) = text.strip_prefix("https://") {
            let (user, host, path) = parts(rest, '/')?;
            if user.is_some() {
                return Err(AddressError::Password);
            }
            (user, host, path)
        } else if let Some(rest) = text.strip_prefix("ssh://") {
            parts(rest, '/')?
        } else if !text.contains("://") && text.contains('@') {
            parts(text, ':')?
        } else {
            return Err(AddressError::Protocol);
        };
        if user.is_some_and(|user| user.contains(':')) {
            return Err(AddressError::Password);
        }
        // ssh reads a host with a hyphen at its start as an option.
        let is_plain = |part: &str| {
            part.starts_with(|first: char| first.is_ascii_alphanumeric())
                && part
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || "-._:".contains(letter))
        };
        if !is_plain(host) || !user.is_none_or(is_plain) || path.is_empty() || path.starts_with('-')
        {
            return Err(AddressError::Form);
        }
        Ok(Self(text.to_owned()))
    }

    /// A repository in a folder of this computer. Only tests use this.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn of_folder(folder: &std::path::Path) -> Self {
        let path = folder.display().to_string().replace('\\', "/");
        Self(format!("file:///{}", path.trim_start_matches('/')))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The address without its protocol, its user, and the ending of the repository.
    #[must_use]
    pub fn short(&self) -> &str {
        let rest = self
            .0
            .split_once("://")
            .map_or(self.0.as_str(), |(_, rest)| rest);
        let rest = match (rest.find('@'), rest.find('/')) {
            (Some(at), slash) if slash.is_none_or(|slash| at < slash) => &rest[at + 1..],
            _ => rest,
        };
        rest.trim_end_matches('/').trim_end_matches(".git")
    }
}

/// The user, the host, and the path.
fn parts(rest: &str, end: char) -> Result<(Option<&str>, &str, &str), AddressError> {
    let (place, path) = rest.split_once(end).ok_or(AddressError::Form)?;
    let (user, host) = match place.rsplit_once('@') {
        Some((user, host)) => (Some(user), host),
        None => (None, place),
    };
    Ok((user, host, path))
}

impl fmt::Display for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_addresses_are_correct_and_have_a_short_form() {
        for (address, short) in [
            (
                "https://example.org/press/letterhead",
                "example.org/press/letterhead",
            ),
            (
                "https://example.org/press/letterhead.git",
                "example.org/press/letterhead",
            ),
            (
                "https://example.org:8443/letterhead/",
                "example.org:8443/letterhead",
            ),
            (
                "ssh://git@example.org/press/letterhead.git",
                "example.org/press/letterhead",
            ),
            (
                "git@example.org:press/letterhead.git",
                "example.org:press/letterhead",
            ),
        ] {
            let parsed = Address::parse(address).unwrap();
            assert_eq!((parsed.as_str(), parsed.short()), (address, short));
        }
    }

    #[test]
    fn an_address_that_starts_a_program_or_reads_a_folder_is_refused() {
        for (address, error) in [
            ("ext::sh -c id", AddressError::Form),
            ("ext::id", AddressError::Protocol),
            ("file:///home/ann/paper", AddressError::Protocol),
            ("/home/ann/paper", AddressError::Protocol),
            ("http://example.org/paper", AddressError::Protocol),
            ("--upload-pack=id", AddressError::Protocol),
            ("ssh://-oProxyCommand=id/paper", AddressError::Form),
            ("-oProxyCommand=id@example.org:paper", AddressError::Form),
            ("git@-oProxyCommand=id:paper", AddressError::Form),
            ("git@example.org:-paper", AddressError::Form),
            ("https://example.org", AddressError::Form),
            ("https:///paper", AddressError::Form),
            ("https://example.org/a\nb", AddressError::Form),
        ] {
            assert_eq!(Address::parse(address), Err(error), "{address}");
        }
    }

    #[test]
    fn a_password_does_not_go_into_a_project_file() {
        for address in [
            "https://ann:secret@example.org/paper",
            "https://token@example.org/paper",
            "ssh://ann:secret@example.org/paper",
        ] {
            assert_eq!(
                Address::parse(address),
                Err(AddressError::Password),
                "{address}"
            );
        }
    }
}
