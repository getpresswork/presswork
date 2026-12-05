use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Join,
    Reset,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct InviteLink {
    pub(crate) kind: Kind,
    pub(crate) server: String,
    pub(crate) token: String,
}

impl fmt::Debug for InviteLink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InviteLink")
            .field("kind", &self.kind)
            .field("server", &self.server)
            .field("token", &"[removed]")
            .finish()
    }
}

const SCHEME: &str = "presswork:";

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Join => "join",
            Self::Reset => "reset",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::Join => "pwi_",
            Self::Reset => "pwr_",
        }
    }
}

pub(crate) fn is_link(text: &str) -> bool {
    text.trim_start()
        .get(..SCHEME.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(SCHEME))
}

impl InviteLink {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if !is_link(text) {
            return None;
        }
        let rest = text[SCHEME.len()..].strip_prefix("//")?;
        let rest = rest.split_once('#').map_or(rest, |(rest, _)| rest);
        let (path, query) = rest.split_once('?')?;
        let path = path.strip_suffix('/').unwrap_or(path);
        let kind = [Kind::Join, Kind::Reset]
            .into_iter()
            .find(|kind| path.eq_ignore_ascii_case(kind.name()))?;
        let mut server = None;
        let mut token = None;
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            let slot = match key {
                "server" => &mut server,
                "token" => &mut token,
                _ => continue,
            };
            if slot.replace(decode(value)?).is_some() {
                return None;
            }
        }
        let (server, token) = (server?, token?);
        (valid_server(&server) && valid_token(&token, kind)).then_some(Self {
            kind,
            server,
            token,
        })
    }

    pub(crate) fn text(&self) -> String {
        format!(
            "presswork://{}?server={}&token={}",
            self.kind.name(),
            encode(&self.server),
            encode(&self.token)
        )
    }
}

fn valid_server(server: &str) -> bool {
    let lower = server.to_ascii_lowercase();
    let host = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"));
    host.is_some_and(|host| !host.is_empty() && !host.starts_with('/'))
        && !server
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
}

fn valid_token(token: &str, kind: Kind) -> bool {
    token.len() > kind.prefix().len()
        && token.starts_with(kind.prefix())
        && token
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

pub(crate) fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        if byte == b'%' {
            let hex = bytes.get(index + 1..index + 3)?;
            if !hex.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            decoded.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            index += 3;
        } else {
            decoded.push(byte);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn join(server: &str, token: &str) -> InviteLink {
        InviteLink {
            kind: Kind::Join,
            server: server.to_owned(),
            token: token.to_owned(),
        }
    }

    #[test]
    fn a_join_link_has_the_server_and_the_token() {
        let link = join("https://press.example.com:8443/team", "pwi_abc123");

        assert_eq!(
            link.text(),
            "presswork://join?server=https%3A%2F%2Fpress.example.com%3A8443%2Fteam&token=pwi_abc123"
        );
        assert_eq!(InviteLink::parse(&link.text()), Some(link));
    }

    #[test]
    fn a_reset_link_has_the_server_and_the_token() {
        let link = InviteLink {
            kind: Kind::Reset,
            server: "http://127.0.0.1:8080".to_owned(),
            token: "pwr_xyz".to_owned(),
        };

        assert!(link.text().starts_with("presswork://reset?"));
        assert_eq!(InviteLink::parse(&link.text()), Some(link));
    }

    #[test]
    fn small_changes_from_browsers_and_systems_are_accepted() {
        let expected = Some(join("https://press.example.com", "pwi_abc"));

        for text in [
            "presswork://join?server=https%3A%2F%2Fpress.example.com&token=pwi_abc",
            "presswork://join/?token=pwi_abc&server=https%3A%2F%2Fpress.example.com",
            "PRESSWORK://join?server=https%3a%2f%2fpress.example.com&token=pwi_abc",
            "presswork://join?server=https://press.example.com&token=pwi_abc",
            " presswork://join?server=https%3A%2F%2Fpress.example.com&token=pwi_abc&from=mail ",
        ] {
            assert_eq!(InviteLink::parse(text), expected, "{text}");
        }
    }

    #[test]
    fn a_server_that_is_not_http_is_refused() {
        for server in [
            "file%3A%2F%2F%2Fetc%2Fpasswd",
            "javascript%3Aalert(1)",
            "ftp%3A%2F%2Fpress.example.com",
            "press.example.com",
            "https%3A%2F%2F",
            "https%3A%2F%2Fpress.example.com%0Aother",
            "https%3A%2F%2Fpress%20example.com",
            "",
        ] {
            let text = format!("presswork://join?server={server}&token=pwi_abc");
            assert_eq!(InviteLink::parse(&text), None, "{text}");
        }
    }

    #[test]
    fn a_token_must_match_the_kind_of_link() {
        for text in [
            "presswork://join?server=https%3A%2F%2Fp.example&token=pwr_abc",
            "presswork://reset?server=https%3A%2F%2Fp.example&token=pwi_abc",
            "presswork://join?server=https%3A%2F%2Fp.example&token=pwi_",
            "presswork://join?server=https%3A%2F%2Fp.example&token=pwi_a%2Fb",
            "presswork://join?server=https%3A%2F%2Fp.example&token=pws_abc",
            "presswork://join?server=https%3A%2F%2Fp.example",
        ] {
            assert_eq!(InviteLink::parse(text), None, "{text}");
        }
    }

    #[test]
    fn other_links_are_refused() {
        for text in [
            "presswork://signin?server=https%3A%2F%2Fp.example&token=pwi_abc",
            "https://join?server=https%3A%2F%2Fp.example&token=pwi_abc",
            "presswork://join?server=https%3A%2F%2Fp.example&server=https%3A%2F%2Fq.example&token=pwi_abc",
            "presswork://join?server=https%3A%2F%2Fp.example%ZZ&token=pwi_abc",
            "presswork://join?server=https%3A%2F%2Fp.example%C3&token=pwi_abc",
            "presswork:",
            "",
        ] {
            assert_eq!(InviteLink::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_link_is_known_by_its_scheme() {
        assert!(is_link("presswork://join?token=pwi_abc"));
        assert!(is_link("Presswork:anything"));
        assert!(!is_link("books/novel"));
        assert!(!is_link(r"C:\books\presswork:x"));
        assert!(!is_link("presswork"));
    }

    #[test]
    fn the_debug_text_hides_the_token() {
        let text = format!("{:?}", join("https://p.example", "pwi_secret"));

        assert!(!text.contains("pwi_secret"), "{text}");
    }
}
