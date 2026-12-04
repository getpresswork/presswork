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
    },
    #[command(about = "Make a password reset link for a user.")]
    ResetPassword {
        #[arg(long, help = "The email address of the user.")]
        email: String,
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

pub async fn execute(pool: &PgPool, data: &Path, command: Command) -> Result<String, CommandError> {
    match command {
        Command::Serve => Ok(String::new()),
        Command::CreateOrganization {
            name,
            administrator,
        } => {
            let organization = links::create_organization(pool, &name).await?;
            let (token, invite) =
                links::invite(pool, organization.id, &administrator, Role::Administrator).await?;
            invited(pool, &invite).await?;
            Ok(format!(
                "Organization: {} ({})\nInvite link for {} (administrator), valid until {}:\n{token}\n",
                organization.name, organization.id, invite.email, invite.expires_at
            ))
        }
        Command::Invite {
            organization,
            email,
            role,
        } => {
            let (token, invite) = links::invite(pool, organization, &email, role).await?;
            invited(pool, &invite).await?;
            Ok(format!(
                "Invite link for {} ({}), valid until {}:\n{token}\n",
                invite.email,
                role.as_str(),
                invite.expires_at
            ))
        }
        Command::ResetPassword { email } => {
            let token = links::reset_link(pool, &email).await?;
            Ok(format!(
                "Password reset link for {email}, valid for 24 hours:\n{token}\n"
            ))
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
    use crate::links::accept_invite;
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
            Command::CreateOrganization {
                name: "Field Press".to_owned(),
                administrator: "ann@example.com".to_owned(),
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
            Command::ResetPassword {
                email: "ann@example.com".to_owned(),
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

        let output = execute(pool, Path::new("data"), off("ANN@example.com"))
            .await
            .unwrap();

        assert!(output.contains("Ann (ann@example.com)"), "{output}");
        assert!(!crate::two_factor::enabled(pool, ann.id).await.unwrap());
        assert!(matches!(
            execute(pool, Path::new("data"), off("nobody@example.com")).await,
            Err(CommandError::ServerAdmin(ServerAdminError::UnknownUser))
        ));
    }
}
