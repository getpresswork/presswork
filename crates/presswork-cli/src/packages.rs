//! Where a book gets its packages, and the command that publishes one for the team.

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use presswork_api::{Membership, Role};
use presswork_client::{Api, ClientError};
use presswork_git::Git;
use presswork_project::Repositories;
use presswork_toolchain::{
    GitPackages, PackageFolders, PackageSources, Packages, TeamPackages, block_on,
};
use presswork_typst::Downloader;

use crate::cli::Publish;
use crate::i18n::FluentArgs;
use crate::run::{Console, Failed, USER_AGENT, data_folder};

const SERVER: &str = "PRESSWORK_SERVER";
const TOKEN: &str = "PRESSWORK_TOKEN";

/// The server of the team, and an access token of the person.
pub(crate) struct Access {
    api: Api,
    token: String,
}

impl Access {
    /// A command line shows to all programs of the computer, so the token is only in the
    /// environment.
    pub(crate) fn of_environment(console: &mut Console<'_>) -> Result<Option<Self>, Failed> {
        let value = |name| std::env::var(name).ok();
        Self::new(value(SERVER), value(TOKEN)).map_err(|id| console.fail(id, &FluentArgs::new()))
    }

    /// Without the two values, an error gives the message that the person gets.
    fn new(server: Option<String>, token: Option<String>) -> Result<Option<Self>, &'static str> {
        let is_set = |value: &String| !value.trim().is_empty();
        match (server.filter(is_set), token.filter(is_set)) {
            (None, None) => Ok(None),
            (Some(_), None) => Err("team-no-token"),
            (None, Some(_)) => Err("team-no-server"),
            (Some(server), Some(token)) => {
                let api = Api::new(&server).map_err(|_| "team-address")?;
                let token = token.trim().to_owned();
                Ok(Some(Self { api, token }))
            }
        }
    }
}

/// The folders with the packages of the person, as in the desktop application, the ones of
/// Typst, and the ones with the packages from Git and of the team that this computer has.
pub(crate) fn folders(repositories: &Repositories) -> Vec<PathBuf> {
    let mut folders = PackageFolders::load(data_folder(PackageFolders::FILE)).with_typst();
    folders.extend(from_git(repositories).iter().flat_map(GitPackages::folders));
    if let Some(root) = data_folder(TeamPackages::FOLDER) {
        folders.extend(TeamPackages::kept(&root));
    }
    folders
}

fn from_git(repositories: &Repositories) -> Option<GitPackages> {
    let root = data_folder(GitPackages::FOLDER).filter(|_| !repositories.is_empty())?;
    Some(GitPackages::new(Git::default(), repositories, &root))
}

/// Gets the packages that this computer does not have. A person starts each build, so the
/// repositories of the project need no question.
pub(crate) fn downloader(
    access: Option<Access>,
    repositories: &Repositories,
) -> Arc<dyn Downloader> {
    Arc::new(PackageSources {
        universe: Packages::in_typst_cache(USER_AGENT),
        git: from_git(repositories),
        team: access
            .zip(data_folder(TeamPackages::FOLDER))
            .map(|(access, root)| TeamPackages::of_all(access.api, access.token, &root)),
    })
}

pub(crate) fn publish(options: &Publish, console: &mut Console<'_>) -> Result<(), Failed> {
    let Some(access) = Access::of_environment(console)? else {
        return Err(console.fail("publish-no-server", &FluentArgs::new()));
    };
    publish_to(
        &access,
        &options.folder,
        options.organization.as_deref(),
        console,
    )
}

fn publish_to(
    access: &Access,
    folder: &Path,
    organization: Option<&str>,
    console: &mut Console<'_>,
) -> Result<(), Failed> {
    let (manifest, archive) =
        presswork_package::pack(folder).map_err(|error| failed(&error, console))?;
    let memberships = asked(access.api.organizations(&access.token), console)?;
    let organization = taker(memberships, organization).map_err(|(id, names)| {
        let mut args = FluentArgs::new();
        args.set("names", console.localizer.list(&names));
        console.fail(id, &args)
    })?;
    let id = organization.organization_id;
    asked(
        access.api.publish_package(&access.token, id, archive, None),
        console,
    )?;
    let mut args = FluentArgs::new();
    args.set("organization", organization.name);
    args.set(
        "package",
        format!("@local/{}:{}", manifest.name, manifest.version),
    );
    console.tell("publish-done", &args);
    Ok(())
}

fn asked<T>(
    request: impl Future<Output = Result<T, ClientError>>,
    console: &mut Console<'_>,
) -> Result<T, Failed> {
    block_on(request)
        .map_err(|error| failed(&error, console))?
        .map_err(|error| failed(&error, console))
}

fn failed(error: &dyn Display, console: &mut Console<'_>) -> Failed {
    let mut args = FluentArgs::new();
    args.set("error", error.to_string());
    console.fail("publish-failed", &args)
}

/// Only an administrator publishes packages. An error has its message and the names in it.
fn taker(
    memberships: Vec<Membership>,
    name: Option<&str>,
) -> Result<Membership, (&'static str, Vec<String>)> {
    let mut managed: Vec<Membership> = memberships
        .into_iter()
        .filter(|membership| membership.role == Role::Administrator)
        .collect();
    if let Some(name) = name {
        managed.retain(|membership| membership.name == name);
        return managed
            .pop()
            .ok_or_else(|| ("publish-unknown-organization", vec![name.to_owned()]));
    }
    if managed.len() > 1 {
        let names = managed.into_iter().map(|membership| membership.name);
        return Err(("publish-more-organizations", names.collect()));
    }
    managed.pop().ok_or(("publish-no-organization", Vec::new()))
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead as _, BufReader, Read as _, Write as _};
    use std::net::TcpListener;

    use uuid::Uuid;

    use super::*;
    use crate::i18n;

    fn member(name: &str, role: Role) -> Membership {
        Membership {
            organization_id: Uuid::from_u128(1),
            name: name.to_owned(),
            role,
            role_name: None,
            permissions: None,
        }
    }

    /// Gives the first answer to the first request, and so on.
    fn serve(answers: Vec<(u16, String)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for (status, body) in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if let Some((name, value)) = line.split_once(':')
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        length = value.trim().parse().unwrap();
                    }
                    if line == "\r\n" {
                        break;
                    }
                }
                reader.read_exact(&mut vec![0; length]).unwrap();
                let size = body.len();
                write!(
                    stream,
                    "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{body}"
                )
                .unwrap();
            }
        });
        address
    }

    fn package() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        let manifest =
            "[package]\nname = \"paper\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n";
        std::fs::write(folder.path().join("typst.toml"), manifest).unwrap();
        std::fs::write(folder.path().join("lib.typ"), "").unwrap();
        folder
    }

    /// The text that the command writes, and whether it did its work.
    fn publish_with(answers: Vec<(u16, String)>, folder: &Path) -> (bool, String) {
        let access = Access {
            api: Api::new(&serve(answers)).unwrap(),
            token: "pwt_ci".to_owned(),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut console = Console::new(i18n::english(), &mut out, &mut err);
        let done = publish_to(&access, folder, None, &mut console).is_ok();
        (done, String::from_utf8(err).unwrap())
    }

    fn organizations() -> (u16, String) {
        let press = member("Field Press", Role::Administrator);
        (200, serde_json::to_string(&[press]).unwrap())
    }

    #[test]
    fn a_server_and_a_token_belong_together() {
        let some = |value: &str| Some(value.to_owned());
        let wrong = |server, token| Access::new(server, token).err();

        assert!(matches!(Access::new(None, some(" ")), Ok(None)));
        assert_eq!(
            wrong(some("https://a.example"), None),
            Some("team-no-token")
        );
        assert_eq!(wrong(None, some("pwt_ci")), Some("team-no-server"));
        assert_eq!(
            wrong(some("ftp://a.example"), some("pwt_ci")),
            Some("team-address")
        );
        let access = Access::new(some("https://a.example"), some("pwt_ci\n"));
        assert_eq!(access.unwrap().unwrap().token, "pwt_ci");
    }

    #[test]
    fn only_an_administrator_publishes_and_names_one_of_more_organizations() {
        let press = || member("Field Press", Role::Administrator);
        let hill = || member("Hill Press", Role::Administrator);
        let guild = || member("Guild", Role::Member);

        assert_eq!(taker(vec![guild(), press()], None), Ok(press()));
        assert_eq!(
            taker(vec![guild()], None),
            Err(("publish-no-organization", Vec::new()))
        );
        assert_eq!(
            taker(vec![press(), hill()], None).map_err(|(id, _)| id),
            Err("publish-more-organizations")
        );
        assert_eq!(taker(vec![press(), hill()], Some("Hill Press")), Ok(hill()));
        assert_eq!(
            taker(vec![press(), guild()], Some("Guild")).map_err(|(id, _)| id),
            Err("publish-unknown-organization")
        );
    }

    #[test]
    fn a_published_package_shows_the_name_for_its_import() {
        let folder = package();
        let published = r#"{"id":"00000000-0000-0000-0000-000000000007","organization_id":"00000000-0000-0000-0000-000000000001","name":"paper","version":"1.0.0","description":null,"authors":[],"license":null,"repository":null,"compiler":null,"size":100,"sha256":"","published_by_name":null,"published_at":"2001-03-04T12:00:00Z"}"#;

        let shown = publish_with(
            vec![organizations(), (201, published.to_owned())],
            folder.path(),
        );

        assert_eq!(
            shown,
            (true, "Field Press now has @local/paper:1.0.0.\n".to_owned())
        );
    }

    #[test]
    fn a_refused_package_and_a_folder_without_a_package_show_the_reason() {
        let folder = package();
        let refused = r#"{"code":"conflict","message":"The version is taken."}"#;

        let (done, shown) = publish_with(
            vec![organizations(), (409, refused.to_owned())],
            folder.path(),
        );
        assert!(!done);
        assert!(shown.contains("The version is taken."), "{shown}");

        let empty = tempfile::tempdir().unwrap();
        let (done, shown) = publish_with(Vec::new(), empty.path());
        assert!(!done);
        assert!(shown.contains("typst.toml"), "{shown}");
    }
}
