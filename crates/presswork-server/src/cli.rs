use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use presswork_api::{AuditAction, Role};
use sqlx::PgPool;
use uuid::Uuid;

use crate::accounts::{self, AccountError};
use crate::audit;
use crate::backup::{self, BackupError, Summary};
use crate::links::{self, LinkError};
use crate::server_admin::{self, ServerAdminError};
use crate::two_factor::{self, TwoFactorError};

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error(transparent)]
    Link(#[from] LinkError),
    #[error(transparent)]
    Backup(#[from] BackupError),
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    ServerAdmin(#[from] ServerAdminError),
    #[error(transparent)]
    TwoFactor(#[from] TwoFactorError),
    #[error(transparent)]
    Account(#[from] AccountError),
}

#[derive(Debug, Parser)]
#[command(
    name = "presswork-server",
    version,
    about = "The Presswork collaboration server."
)]
pub struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

impl Cli {
    #[must_use]
    pub fn command(&self) -> Command {
        self.command.clone().unwrap_or(Command::Serve)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum Command {
    #[command(about = "Run the server. This is the default command.")]
    Serve,
    #[command(about = "Make an organization and an invite link for its first administrator.")]
    CreateOrganization {
        #[arg(long, help = "The name of the organization.")]
        name: String,
        #[arg(long, help = "The email address of the first administrator.")]
        administrator: String,
        #[arg(long, help = MESSAGE_HELP)]
        message: bool,
    },
    #[command(about = "Make an invite link for a person.")]
    Invite {
        #[arg(long, help = "The ID of the organization.")]
        organization: Uuid,
        #[arg(long, help = "The email address of the person.")]
        email: String,
        #[arg(
            long,
            default_value = "member",
            value_parser = parse_role,
            help = "The role in the organization: administrator or member."
        )]
        role: Role,
        #[arg(long, help = MESSAGE_HELP)]
        message: bool,
    },
    #[command(about = "Make a password reset link for a user.")]
    ResetPassword {
        #[arg(long, help = "The email address of the user.")]
        email: String,
        #[arg(long, help = MESSAGE_HELP)]
        message: bool,
    },
    #[command(about = "Give a user the server administrator role, or remove it.")]
    ServerAdmin {
        #[arg(long, help = "The email address of the user.")]
        email: String,
        #[arg(long, help = "Remove the role in place of giving it.")]
        remove: bool,
    },
    #[command(
        about = "Turn off two-factor sign-in for a user who cannot get a code. The recovery codes are deleted."
    )]
    TwoFactorOff {
        #[arg(long, help = "The email address of the user.")]
        email: String,
    },
    #[command(about = "Write a backup of the database and the library files to a file.")]
    Backup {
        #[arg(long, help = "The new backup file, for example presswork.tar.gz.")]
        output: PathBuf,
    },
    #[command(about = "Restore a backup into an empty database and an empty data folder.")]
    Restore {
        #[arg(long, help = "The backup file.")]
        input: PathBuf,
    },
    #[command(about = "Check that a backup file is complete. This command needs no database.")]
    CheckBackup {
        #[arg(long, help = "The backup file.")]
        input: PathBuf,
    },
}

pub async fn check_backup(input: &Path) -> Result<String, CommandError> {
    let file = input.to_owned();
    let summary = tokio::task::spawn_blocking(move || backup::verify(&file))
        .await
        .map_err(|error| BackupError::File(std::io::Error::other(error)))??;
    Ok(format!(
        "The backup {} is complete: {}\n",
        input.display(),
        describe(&summary)
    ))
}
fn describe(summary: &Summary) -> String {
    format!(
        "{} tables, {} rows, {} library files, database version {}",
        summary.tables, summary.rows, summary.files, summary.migration
    )
}

async fn invited(pool: &PgPool, invite: &links::Invite) -> Result<(), sqlx::Error> {
    audit::record(
        pool,
        invite.organization_id,
        None,
        AuditAction::InviteMade,
        &invite.email,
        invite.role.as_str(),
    )
    .await
}

fn parse_role(text: &str) -> Result<Role, String> {
    Role::parse(text).ok_or_else(|| format!("{text} is not a role. Use administrator or member."))
}

const MESSAGE_HELP: &str = "Write a message that you can send to the person as it is. The message needs the public address of the server (PRESSWORK_PUBLIC_URL).";
const NO_PUBLIC_ADDRESS: &str =
    "To get a message to send, set PRESSWORK_PUBLIC_URL to the public address of the server.\n";

fn invite_message(
    organization: &str,
    server: &str,
    token: &str,
    expires_at: jiff::Timestamp,
) -> String {
    let until = expires_at.strftime("%Y-%m-%d %H:%M UTC");
    format!(
        "You have an invite to {organization} on Presswork.\n\n\
         1. Install Presswork from getpresswork.github.io/presswork.\n\
         2. Open Presswork. Select Connect to a server…, then Use an invite.\n\
         3. Paste this message into Invite token. Presswork then fills in the server address and the token.\n\
         4. Type your name and a password with 12 or more characters. Select Join.\n\n\
         Server address: {server}\n\
         Invite token: {token}\n\n\
         The invite is valid until {until} and for one use.\n"
    )
}

fn reset_message(server: &str, token: &str) -> String {
    format!(
        "You have a reset token for your Presswork account.\n\n\
         1. Open Presswork. Select Connect to a server…, then Use a reset token.\n\
         2. Paste this message into Reset token. Presswork then fills in the server address and the token.\n\
         3. Type a new password with 12 or more characters. Select Set password.\n\n\
         Server address: {server}\n\
         Reset token: {token}\n\n\
         The token is valid for 24 hours and for one use. A new password ends all your sessions.\n"
    )
}

fn token_output(
    message: bool,
    public_url: Option<&str>,
    email: &str,
    plain: String,
    ready: impl FnOnce(&str) -> String,
) -> String {
    match (message, public_url) {
        (false, _) => plain,
        (true, None) => plain + NO_PUBLIC_ADDRESS,
        (true, Some(server)) => format!("Send this message to {email}:\n\n{}", ready(server)),
    }
}

pub async fn execute(
    pool: &PgPool,
    data: &Path,
    public_url: Option<&str>,
    command: Command,
) -> Result<String, CommandError> {
    match command {
        Command::Serve => Ok(String::new()),
        Command::CreateOrganization {
            name,
            administrator,
            message,
        } => {
            let organization = links::create_organization(pool, &name).await?;
            let (token, invite) =
                links::invite(pool, organization.id, &administrator, Role::Administrator).await?;
            invited(pool, &invite).await?;
            let plain = format!(
                "Invite link for {} (administrator), valid until {}:\n{token}\n",
                invite.email, invite.expires_at
            );
            let output = token_output(message, public_url, &invite.email, plain, |server| {
                invite_message(&organization.name, server, &token, invite.expires_at)
            });
            Ok(format!(
                "Organization: {} ({})\n{output}",
                organization.name, organization.id
            ))
        }
        Command::Invite {
            organization,
            email,
            role,
            message,
        } => {
            let (token, invite) = links::invite(pool, organization, &email, role).await?;
            invited(pool, &invite).await?;
            let name = if message {
                links::organization_name(pool, organization)
                    .await?
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let plain = format!(
                "Invite link for {} ({}), valid until {}:\n{token}\n",
                invite.email,
                role.as_str(),
                invite.expires_at
            );
            Ok(token_output(
                message,
                public_url,
                &invite.email,
                plain,
                |server| invite_message(&name, server, &token, invite.expires_at),
            ))
        }
        Command::ResetPassword { email, message } => {
            let token = links::reset_link(pool, &email).await?;
            let plain = format!("Password reset link for {email}, valid for 24 hours:\n{token}\n");
            Ok(token_output(message, public_url, &email, plain, |server| {
                reset_message(server, &token)
            }))
        }
        Command::Backup { output } => {
            let summary = backup::backup(pool, data, &output).await?;
            Ok(format!(
                "Backup written to {}: {}\n",
                output.display(),
                describe(&summary)
            ))
        }
        Command::CheckBackup { input } => check_backup(&input).await,
        Command::ServerAdmin { email, remove } => {
            let user = server_admin::set_by_email(pool, &email, !remove).await?;
            let state = if user.server_admin { "is" } else { "is not" };
            Ok(format!(
                "{} ({}) {state} a server administrator now.\n",
                user.name, user.email
            ))
        }
        Command::TwoFactorOff { email } => {
            let user = accounts::find_user(pool, &email)
                .await?
                .ok_or(ServerAdminError::UnknownUser)?;
            two_factor::turn_off(pool, user.id).await?;
            Ok(format!(
                "Two-factor sign-in is off for {} ({}).\n",
                user.name, user.email
            ))
        }
        Command::Restore { input } => {
            let summary = backup::restore(pool, data, &input).await?;
            Ok(format!(
                "Backup restored from {}: {}\nStart the server to make the search index again.\n",
                input.display(),
                describe(&summary)
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links::tests::join as accept_invite;
    use crate::testing::test_database;

    fn parse(arguments: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("presswork-server").chain(arguments.iter().copied()))
    }

    #[test]
    fn no_command_means_serve() {
        assert_eq!(parse(&[]).unwrap().command(), Command::Serve);
        assert_eq!(parse(&["serve"]).unwrap().command(), Command::Serve);
    }

    #[test]
    fn invite_reads_the_organization_the_email_and_the_role() {
        let organization = Uuid::now_v7();

        let cli = parse(&[
            "invite",
            "--organization",
            &organization.to_string(),
            "--email",
            "bob@example.com",
            "--role",
            "administrator",
        ])
        .unwrap();

        assert_eq!(
            cli.command(),
            Command::Invite {
                organization,
                email: "bob@example.com".to_owned(),
                role: Role::Administrator,
                message: false,
            }
        );
    }

    #[test]
    fn the_role_of_an_invite_is_member_by_default() {
        let cli = parse(&[
            "invite",
            "--organization",
            &Uuid::now_v7().to_string(),
            "--email",
            "bob@example.com",
        ])
        .unwrap();

        assert!(matches!(
            cli.command(),
            Command::Invite {
                role: Role::Member,
                ..
            }
        ));
    }

    #[test]
    fn the_message_flag_is_off_by_default_and_reads_on_the_token_commands() {
        let organization = Uuid::now_v7().to_string();
        let invite = [
            "invite",
            "--organization",
            &organization,
            "--email",
            "b@x.org",
        ];
        let create = [
            "create-organization",
            "--name",
            "Field Press",
            "--administrator",
            "a@x.org",
        ];
        let reset = ["reset-password", "--email", "a@x.org"];

        for arguments in [&invite[..], &create[..], &reset[..]] {
            let flagged: Vec<&str> = arguments.iter().copied().chain(["--message"]).collect();
            assert_eq!(
                message_flag(&parse(arguments).unwrap().command()),
                Some(false)
            );
            assert_eq!(
                message_flag(&parse(&flagged).unwrap().command()),
                Some(true)
            );
        }
    }

    fn message_flag(command: &Command) -> Option<bool> {
        match command {
            Command::Invite { message, .. }
            | Command::CreateOrganization { message, .. }
            | Command::ResetPassword { message, .. } => Some(*message),
            _ => None,
        }
    }

    fn pasted(message: &str) -> (Option<&str>, Option<&str>) {
        let words = || message.split_whitespace();
        (
            words().find(|word| word.starts_with("http://") || word.starts_with("https://")),
            words().find(|word| word.starts_with("pwi_") || word.starts_with("pwr_")),
        )
    }

    #[test]
    fn the_invite_message_is_the_same_as_in_the_desktop_app() {
        let until: jiff::Timestamp = "2026-12-11T14:05:00Z".parse().unwrap();

        let message = invite_message("Field Press", "https://press.example.com", "pwi_new", until);

        assert_eq!(
            message,
            "You have an invite to Field Press on Presswork.\n\
             \n\
             1. Install Presswork from getpresswork.github.io/presswork.\n\
             2. Open Presswork. Select Connect to a server…, then Use an invite.\n\
             3. Paste this message into Invite token. Presswork then fills in the server address and the token.\n\
             4. Type your name and a password with 12 or more characters. Select Join.\n\
             \n\
             Server address: https://press.example.com\n\
             Invite token: pwi_new\n\
             \n\
             The invite is valid until 2026-12-11 14:05 UTC and for one use.\n"
        );
        assert_eq!(
            pasted(&message),
            (Some("https://press.example.com"), Some("pwi_new"))
        );
    }

    #[test]
    fn the_reset_message_tells_the_steps_the_server_and_the_token() {
        let message = reset_message("https://press.example.com", "pwr_new");

        for part in [
            "Select Connect to a server…, then Use a reset token.",
            "Paste this message into Reset token.",
            "Select Set password.",
            "Server address: https://press.example.com\nReset token: pwr_new\n",
            "valid for 24 hours and for one use",
        ] {
            assert!(message.contains(part), "{part} is not in {message}");
        }
        assert_eq!(
            pasted(&message),
            (Some("https://press.example.com"), Some("pwr_new"))
        );
    }

    #[test]
    fn backup_and_restore_read_a_file() {
        assert_eq!(
            parse(&["backup", "--output", "presswork.tar.gz"])
                .unwrap()
                .command(),
            Command::Backup {
                output: PathBuf::from("presswork.tar.gz")
            }
        );
        assert_eq!(
            parse(&["restore", "--input", "presswork.tar.gz"])
                .unwrap()
                .command(),
            Command::Restore {
                input: PathBuf::from("presswork.tar.gz")
            }
        );
        assert!(parse(&["backup"]).is_err());
    }

    #[test]
    fn server_admin_reads_the_email_and_the_remove_flag() {
        assert_eq!(
            parse(&["server-admin", "--email", "ann@example.com"])
                .unwrap()
                .command(),
            Command::ServerAdmin {
                email: "ann@example.com".to_owned(),
                remove: false
            }
        );
        assert!(matches!(
            parse(&["server-admin", "--email", "ann@example.com", "--remove"])
                .unwrap()
                .command(),
            Command::ServerAdmin { remove: true, .. }
        ));
    }

    #[test]
    fn check_backup_reads_a_file() {
        assert_eq!(
            parse(&["check-backup", "--input", "presswork.tar.gz"])
                .unwrap()
                .command(),
            Command::CheckBackup {
                input: PathBuf::from("presswork.tar.gz")
            }
        );
    }

    #[tokio::test]
    async fn check_backup_tells_a_missing_file() {
        let folder = tempfile::tempdir().unwrap();

        let result = check_backup(&folder.path().join("missing.tar.gz")).await;

        assert!(matches!(
            result,
            Err(CommandError::Backup(BackupError::File(_)))
        ));
    }

    #[test]
    fn a_summary_tells_the_counts() {
        let summary = Summary {
            tables: 30,
            rows: 1200,
            files: 4,
            migration: 19,
        };

        assert_eq!(
            describe(&summary),
            "30 tables, 1200 rows, 4 library files, database version 19"
        );
    }

    #[test]
    fn an_unknown_role_is_an_error() {
        let result = parse(&[
            "invite",
            "--organization",
            &Uuid::now_v7().to_string(),
            "--email",
            "bob@example.com",
            "--role",
            "owner",
        ]);

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn create_organization_prints_an_invite_for_the_first_administrator() {
        let Some(database) = test_database().await else {
            return;
        };

        let output = execute(
            &database.pool,
            Path::new("data"),
            None,
            Command::CreateOrganization {
                name: "Field Press".to_owned(),
                administrator: "ann@example.com".to_owned(),
                message: false,
            },
        )
        .await
        .unwrap();

        assert!(output.contains("Field Press"), "{output}");
        let token = output
            .split_whitespace()
            .find(|word| word.starts_with("pwi_"))
            .unwrap();
        let accepted = accept_invite(
            &database.pool,
            token,
            "Ann",
            "correct horse battery",
            "Laptop",
        )
        .await
        .unwrap();
        assert_eq!(accepted.role, Role::Administrator);
        let events = audit::events(&database.pool, accepted.organization_id)
            .await
            .unwrap();
        assert_eq!(events.last().unwrap().action, AuditAction::InviteMade);
        assert_eq!(events.last().unwrap().actor_name, None);
    }

    #[tokio::test]
    async fn reset_password_prints_a_reset_link() {
        let Some(database) = test_database().await else {
            return;
        };
        crate::accounts::create_user(
            &database.pool,
            "ann@example.com",
            "Ann",
            "correct horse battery",
        )
        .await
        .unwrap();

        let output = execute(
            &database.pool,
            Path::new("data"),
            None,
            Command::ResetPassword {
                email: "ann@example.com".to_owned(),
                message: false,
            },
        )
        .await
        .unwrap();

        assert!(
            output
                .split_whitespace()
                .any(|word| word.starts_with("pwr_")),
            "{output}"
        );
    }

    #[tokio::test]
    async fn the_message_flag_prints_a_message_to_send_with_the_public_address() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        crate::accounts::create_user(pool, "ann@example.com", "Ann", "correct horse battery")
            .await
            .unwrap();
        let server = Some("https://press.example.com");
        let data = Path::new("data");

        let created = execute(
            pool,
            data,
            server,
            Command::CreateOrganization {
                name: "Field Press".to_owned(),
                administrator: "eve@example.com".to_owned(),
                message: true,
            },
        )
        .await
        .unwrap();
        let organization = created
            .split(['(', ')'])
            .nth(1)
            .and_then(|id| id.parse::<Uuid>().ok())
            .unwrap();
        let invited = execute(
            pool,
            data,
            server,
            Command::Invite {
                organization,
                email: "bob@example.com".to_owned(),
                role: Role::Member,
                message: true,
            },
        )
        .await
        .unwrap();
        let reset = execute(
            pool,
            data,
            server,
            Command::ResetPassword {
                email: "ann@example.com".to_owned(),
                message: true,
            },
        )
        .await
        .unwrap();

        assert!(created.contains("Send this message to eve@example.com:\n\nYou have an invite to Field Press on Presswork."), "{created}");
        assert!(invited.starts_with("Send this message to bob@example.com:\n\nYou have an invite to Field Press on Presswork."), "{invited}");
        assert!(
            reset.starts_with("Send this message to ann@example.com:\n\n"),
            "{reset}"
        );
        for output in [&created, &invited, &reset] {
            assert_eq!(pasted(output).0, server, "{output}");
            assert!(pasted(output).1.is_some(), "{output}");
        }
    }

    #[tokio::test]
    async fn the_message_flag_without_a_public_address_prints_the_token_and_a_hint() {
        let Some(database) = test_database().await else {
            return;
        };

        let output = execute(
            &database.pool,
            Path::new("data"),
            None,
            Command::CreateOrganization {
                name: "Field Press".to_owned(),
                administrator: "eve@example.com".to_owned(),
                message: true,
            },
        )
        .await
        .unwrap();

        assert!(
            output.contains("Invite link for eve@example.com (administrator)"),
            "{output}"
        );
        assert!(output.ends_with(NO_PUBLIC_ADDRESS), "{output}");
        assert!(!output.contains("You have an invite"), "{output}");
    }

    #[test]
    fn two_factor_off_reads_the_email() {
        assert_eq!(
            parse(&["two-factor-off", "--email", "ann@example.com"])
                .unwrap()
                .command(),
            Command::TwoFactorOff {
                email: "ann@example.com".to_owned()
            }
        );
    }

    #[tokio::test]
    async fn two_factor_off_removes_two_factor_sign_in_of_a_user() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let ann = crate::accounts::create_user(pool, "ann@example.com", "Ann", "correct horse")
            .await
            .unwrap();
        sqlx::query("UPDATE users SET totp_secret = '\\x01' WHERE id = $1")
            .bind(ann.id)
            .execute(pool)
            .await
            .unwrap();
        let off = |email: &str| Command::TwoFactorOff {
            email: email.to_owned(),
        };

        let output = execute(pool, Path::new("data"), None, off("ANN@example.com"))
            .await
            .unwrap();

        assert!(output.contains("Ann (ann@example.com)"), "{output}");
        assert!(!crate::two_factor::enabled(pool, ann.id).await.unwrap());
        assert!(matches!(
            execute(pool, Path::new("data"), None, off("nobody@example.com")).await,
            Err(CommandError::ServerAdmin(ServerAdminError::UnknownUser))
        ));
    }
}
