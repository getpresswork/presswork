use presswork_toolchain::{Client, Release, Version};

pub(crate) const RELEASES: &str =
    "https://api.github.com/repos/getpresswork/presswork/releases?per_page=100";
const RELEASE_PAGE: &str = "https://github.com/getpresswork/presswork/releases/tag/v";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Update {
    pub(crate) version: Version,
    pub(crate) page: String,
}

pub(crate) const SETTING: &str = "PRESSWORK_UPDATE_CHECK";

pub(crate) fn newest(current: &Version, releases: &[Release]) -> Option<Update> {
    releases
        .iter()
        .map(|release| &release.version)
        .filter(|version| version.pre.is_empty() || !current.pre.is_empty())
        .filter(|version| *version > current)
        .max()
        .map(|version| Update {
            version: version.clone(),
            page: format!("{RELEASE_PAGE}{version}"),
        })
}

pub(crate) fn is_on(setting: Option<&str>) -> bool {
    !setting.is_some_and(|setting| {
        ["off", "0", "false"].contains(&setting.trim().to_ascii_lowercase().as_str())
    })
}

pub(crate) async fn check(
    releases: String,
    user_agent: String,
    current: Version,
) -> Option<Update> {
    let client = Client::with_releases(&user_agent, &releases).ok()?;
    match client.releases().await {
        Ok(releases) => newest(&current, &releases),
        Err(error) => {
            tracing::debug!(%error, "The update check failed");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Route, serve};

    fn release(version: &str) -> Release {
        Release {
            version: Version::parse(version).unwrap(),
            files: Vec::new(),
        }
    }

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn the_newest_later_release_is_the_update() {
        let releases = [release("0.2.0"), release("0.5.0"), release("0.4.0")];

        let update = newest(&version("0.3.0"), &releases).unwrap();

        assert_eq!(update.version, version("0.5.0"));
        assert_eq!(
            update.page,
            "https://github.com/getpresswork/presswork/releases/tag/v0.5.0"
        );
    }

    #[test]
    fn the_same_or_an_older_release_is_no_update() {
        let releases = [release("0.2.0"), release("0.3.0")];

        assert_eq!(newest(&version("0.3.0"), &releases), None);
        assert_eq!(newest(&version("0.3.0"), &[]), None);
    }

    #[test]
    fn a_test_release_is_an_update_only_for_a_test_release() {
        let releases = [release("0.4.0-rc.1")];

        assert_eq!(newest(&version("0.3.0"), &releases), None);
        assert_eq!(
            newest(&version("0.4.0-beta.2"), &releases).map(|update| update.version),
            Some(version("0.4.0-rc.1"))
        );
    }

    #[test]
    fn the_setting_off_or_0_stops_the_check() {
        assert!(is_on(None));
        assert!(is_on(Some("on")));
        for setting in ["off", "OFF", "0", "false", " off "] {
            assert!(!is_on(Some(setting)), "{setting}");
        }
    }

    #[test]
    fn the_check_reads_the_releases_of_presswork() {
        let base = serve(vec![Route::new(
            "GET /releases",
            r#"[{ "tag_name": "nightly", "assets": [] },
                { "tag_name": "v0.4.0", "draft": false, "assets": [] },
                { "tag_name": "v0.9.0", "draft": true, "assets": [] }]"#,
        )]);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let update = runtime.block_on(check(
            format!("{base}/releases"),
            "Presswork tests".to_owned(),
            version("0.3.0"),
        ));

        assert_eq!(update.map(|update| update.version), Some(version("0.4.0")));
    }

    #[test]
    fn a_failed_check_gives_no_update() {
        let base = serve(vec![Route::new("GET /releases", "rate limit").status(403)]);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let update = runtime.block_on(check(
            format!("{base}/releases"),
            "Presswork tests".to_owned(),
            version("0.3.0"),
        ));

        assert_eq!(update, None);
    }
}
