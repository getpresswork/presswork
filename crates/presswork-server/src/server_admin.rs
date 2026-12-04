use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{
    AuditAction, CreatedInvite, CreatedOrganization, FailedJob, JobCounts, Me, MeChange,
    NewOrganization, ResetLink, Role, ServerOrganization, ServerOverview, ServerUser, SummaryEmail,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::backup::{self, Schedule};
use crate::links::{self, LinkError};
use crate::{audit, database};

const MAX_USERS: i64 = 1000;
const MAX_JOBS: i64 = 200;
const ACTIVE_DAYS: i32 = 30;
const RESET_HOURS: i64 = 24;

#[derive(Debug, thiserror::Error)]
pub enum ServerAdminError {
    #[error("no user has this email address")]
    UnknownUser,
    #[error("the person is not a user of the server")]
    NotFound,
    #[error("the server must keep one server administrator or more")]
    LastServerAdmin,
    #[error(transparent)]
    Link(#[from] LinkError),
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

type UserRow = (
    Uuid,
    String,
    String,
    SqlTimestamp,
    i64,
    bool,
    Option<SqlTimestamp>,
);

const USER_SELECT: &str = "SELECT users.id, users.name, users.email, users.created_at, \
     (SELECT count(*) FROM memberships WHERE memberships.user_id = users.id), \
     users.server_admin, \
     (SELECT max(last_used_at) FROM sessions WHERE sessions.user_id = users.id) \
     FROM users";

fn user(
    (id, name, email, created_at, organizations, server_admin, last_seen): UserRow,
) -> ServerUser {
    ServerUser {
        id,
        name,
        email,
        created_at: created_at.to_jiff(),
        organizations,
        server_admin,
        last_seen: last_seen.map(SqlTimestamp::to_jiff),
    }
}

pub async fn is_server_admin(pool: &PgPool, user_id: Uuid) -> Result<bool, sqlx::Error> {
    Ok(
        sqlx::query_scalar("SELECT server_admin FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await?
            .unwrap_or(false),
    )
}

pub async fn me(pool: &PgPool, user_id: Uuid) -> Result<Me, ServerAdminError> {
    let row: Option<(Uuid, String, String, bool, String, bool)> = sqlx::query_as(
        "SELECT id, name, email, server_admin, summary_email, totp_secret IS NOT NULL \
         FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    let (id, name, email, server_admin, summary_email, two_factor) =
        row.ok_or(ServerAdminError::NotFound)?;
    Ok(Me {
        id,
        name,
        email,
        server_admin,
        summary_email: SummaryEmail::parse(&summary_email),
        two_factor,
    })
}

pub async fn change_me(
    pool: &PgPool,
    user_id: Uuid,
    change: &MeChange,
) -> Result<Me, ServerAdminError> {
    if let Some(summary_email) = change.summary_email {
        sqlx::query("UPDATE users SET summary_email = $2 WHERE id = $1")
            .bind(user_id)
            .bind(summary_email.as_str())
            .execute(pool)
            .await?;
    }
    me(pool, user_id).await
}

pub async fn set_by_email(
    pool: &PgPool,
    email: &str,
    server_admin: bool,
) -> Result<Me, ServerAdminError> {
    let id: Option<Uuid> = sqlx::query_scalar(
        "UPDATE users SET server_admin = $2 WHERE lower(email) = lower($1) RETURNING id",
    )
    .bind(email.trim())
    .bind(server_admin)
    .fetch_optional(pool)
    .await?;
    me(pool, id.ok_or(ServerAdminError::UnknownUser)?).await
}

pub async fn set_role(
    pool: &PgPool,
    user_id: Uuid,
    server_admin: bool,
) -> Result<ServerUser, ServerAdminError> {
    let mut transaction = pool.begin().await?;
    let admins: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE server_admin FOR UPDATE")
            .fetch_all(&mut *transaction)
            .await?;
    if !server_admin && admins == [user_id] {
        return Err(ServerAdminError::LastServerAdmin);
    }
    let changed = sqlx::query("UPDATE users SET server_admin = $2 WHERE id = $1")
        .bind(user_id)
        .bind(server_admin)
        .execute(&mut *transaction)
        .await?;
    if changed.rows_affected() == 0 {
        return Err(ServerAdminError::NotFound);
    }
    let row: UserRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{USER_SELECT} WHERE users.id = $1"
    )))
    .bind(user_id)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(user(row))
}

pub async fn overview(
    pool: &PgPool,
    started_at: jiff::Timestamp,
    schedule: Option<&Schedule>,
) -> Result<ServerOverview, ServerAdminError> {
    let row: (i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT \
         (SELECT count(*) FROM organizations), \
         (SELECT count(*) FROM users), \
         (SELECT count(*) FROM users WHERE server_admin), \
         (SELECT count(*) FROM sessions \
            WHERE last_used_at > now() - make_interval(days => $1)), \
         (SELECT count(*) FROM library_files), \
         (SELECT coalesce(sum(size), 0)::BIGINT FROM library_files), \
         (SELECT count(*) FROM jobs WHERE state = 'queued'), \
         (SELECT count(*) FROM jobs WHERE state = 'running'), \
         (SELECT count(*) FROM jobs WHERE state = 'failed')",
    )
    .bind(ACTIVE_DAYS)
    .fetch_one(pool)
    .await?;
    let (
        organizations,
        users,
        server_admins,
        active_sessions,
        library_files,
        library_bytes,
        queued,
        running,
        failed,
    ) = row;
    let backups = match schedule.cloned() {
        Some(schedule) => tokio::task::spawn_blocking(move || backup::backup_state(&schedule))
            .await
            .ok(),
        None => None,
    };
    Ok(ServerOverview {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        database_version: database::latest_migration(),
        started_at,
        organizations,
        users,
        server_admins,
        active_sessions,
        library_files,
        library_bytes,
        jobs: JobCounts {
            queued,
            running,
            failed,
        },
        backups,
    })
}

pub async fn organizations(pool: &PgPool) -> Result<Vec<ServerOrganization>, ServerAdminError> {
    let rows: Vec<(Uuid, String, SqlTimestamp, i64, i64, i64)> = sqlx::query_as(
        "SELECT organizations.id, organizations.name, organizations.created_at, \
         (SELECT count(*) FROM memberships WHERE organization_id = organizations.id), \
         (SELECT count(*) FROM projects WHERE organization_id = organizations.id), \
         (SELECT coalesce(sum(library_files.size), 0)::BIGINT FROM works \
            JOIN editions ON editions.work_id = works.id \
            JOIN library_files ON library_files.edition_id = editions.id \
            WHERE works.organization_id = organizations.id) \
         FROM organizations ORDER BY lower(organizations.name), organizations.id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, name, created_at, members, projects, file_bytes)| ServerOrganization {
                id,
                name,
                created_at: created_at.to_jiff(),
                members,
                projects,
                file_bytes,
            },
        )
        .collect())
}

pub async fn create_organization(
    pool: &PgPool,
    actor: Uuid,
    request: &NewOrganization,
) -> Result<CreatedOrganization, ServerAdminError> {
    let organization = links::create_organization(pool, &request.name).await?;
    let (token, invite) = links::invite(
        pool,
        organization.id,
        &request.administrator,
        Role::Administrator,
    )
    .await?;
    audit::record(
        pool,
        organization.id,
        Some(actor),
        AuditAction::InviteMade,
        &invite.email,
        Role::Administrator.as_str(),
    )
    .await?;
    Ok(CreatedOrganization {
        id: organization.id,
        name: organization.name,
        invite: CreatedInvite {
            token,
            email: invite.email,
            role: invite.role,
            expires_at: invite.expires_at,
            emailed: false,
        },
    })
}

pub async fn users(pool: &PgPool) -> Result<Vec<ServerUser>, ServerAdminError> {
    let rows: Vec<UserRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{USER_SELECT} ORDER BY lower(users.name), users.id LIMIT {MAX_USERS}"
    )))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(user).collect())
}

pub async fn reset_link(pool: &PgPool, user_id: Uuid) -> Result<ResetLink, ServerAdminError> {
    let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?
        .ok_or(ServerAdminError::NotFound)?;
    let token = links::reset_link(pool, &email).await?;
    let expires_at = jiff::Timestamp::now()
        .checked_add(jiff::SignedDuration::from_hours(RESET_HOURS))
        .unwrap_or_else(|_| jiff::Timestamp::now());
    Ok(ResetLink {
        token,
        email,
        expires_at,
        emailed: false,
    })
}

pub async fn failed_jobs(pool: &PgPool) -> Result<Vec<FailedJob>, ServerAdminError> {
    let rows: Vec<(Uuid, String, i32, Option<String>, SqlTimestamp)> = sqlx::query_as(
        "SELECT id, kind, attempts, last_error, updated_at FROM jobs WHERE state = 'failed' \
         ORDER BY updated_at DESC, id DESC LIMIT $1",
    )
    .bind(MAX_JOBS)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, kind, attempts, last_error, updated_at)| FailedJob {
            id,
            kind,
            attempts,
            last_error,
            updated_at: updated_at.to_jiff(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts;
    use crate::testing::test_database;

    async fn user_named(pool: &PgPool, email: &str, name: &str) -> Uuid {
        accounts::create_user(pool, email, name, "correct horse battery")
            .await
            .unwrap()
            .id
    }

    #[tokio::test]
    async fn the_command_makes_a_server_administrator_and_me_tells_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let ann = user_named(&database.pool, "ann@example.com", "Ann").await;
        assert!(!is_server_admin(&database.pool, ann).await.unwrap());

        let made = set_by_email(&database.pool, "ANN@example.com", true)
            .await
            .unwrap();

        assert!(made.server_admin);
        assert!(is_server_admin(&database.pool, ann).await.unwrap());
        assert_eq!(me(&database.pool, ann).await.unwrap().name, "Ann");
        assert!(matches!(
            set_by_email(&database.pool, "nobody@example.com", true).await,
            Err(ServerAdminError::UnknownUser)
        ));
        assert!(
            !is_server_admin(&database.pool, Uuid::now_v7())
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn the_last_server_administrator_keeps_the_role() {
        let Some(database) = test_database().await else {
            return;
        };
        let ann = user_named(&database.pool, "ann@example.com", "Ann").await;
        let bob = user_named(&database.pool, "bob@example.com", "Bob").await;
        set_by_email(&database.pool, "ann@example.com", true)
            .await
            .unwrap();

        assert!(matches!(
            set_role(&database.pool, ann, false).await,
            Err(ServerAdminError::LastServerAdmin)
        ));
        assert!(
            set_role(&database.pool, bob, true)
                .await
                .unwrap()
                .server_admin
        );
        assert!(
            !set_role(&database.pool, ann, false)
                .await
                .unwrap()
                .server_admin
        );
        assert!(matches!(
            set_role(&database.pool, Uuid::now_v7(), true).await,
            Err(ServerAdminError::NotFound)
        ));
    }

    #[tokio::test]
    async fn the_overview_counts_the_whole_server() {
        let Some(database) = test_database().await else {
            return;
        };
        user_named(&database.pool, "ann@example.com", "Ann").await;
        links::create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let started = jiff::Timestamp::now();

        let found = overview(&database.pool, started, None).await.unwrap();

        assert_eq!(found.organizations, 1);
        assert_eq!(found.users, 1);
        assert_eq!(found.server_admins, 0);
        assert_eq!(found.jobs, JobCounts::default());
        assert_eq!(found.started_at, started);
        assert_eq!(found.database_version, database::latest_migration());
        assert_eq!(found.backups, None);
    }

    #[tokio::test]
    async fn a_new_organization_gets_an_invite_for_its_administrator_in_the_audit() {
        let Some(database) = test_database().await else {
            return;
        };
        let ann = user_named(&database.pool, "ann@example.com", "Ann").await;

        let made = create_organization(
            &database.pool,
            ann,
            &NewOrganization {
                name: "Field Press".to_owned(),
                administrator: "cy@example.com".to_owned(),
            },
        )
        .await
        .unwrap();

        assert!(made.invite.token.starts_with("pwi_"));
        assert_eq!(made.invite.role, Role::Administrator);
        let listed = organizations(&database.pool).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Field Press");
        assert_eq!(listed[0].members, 0);
        let events = audit::events(&database.pool, made.id).await.unwrap();
        assert_eq!(events[0].actor_name.as_deref(), Some("Ann"));
        assert!(matches!(
            create_organization(
                &database.pool,
                ann,
                &NewOrganization {
                    name: " ".to_owned(),
                    administrator: "cy@example.com".to_owned(),
                },
            )
            .await,
            Err(ServerAdminError::Link(LinkError::InvalidName))
        ));
    }

    #[tokio::test]
    async fn users_come_with_their_organizations_and_a_reset_link_works() {
        let Some(database) = test_database().await else {
            return;
        };
        let bob = user_named(&database.pool, "bob@example.com", "bob").await;
        user_named(&database.pool, "ann@example.com", "Ann").await;

        let listed = users(&database.pool).await.unwrap();
        let link = reset_link(&database.pool, bob).await.unwrap();

        let names: Vec<&str> = listed.iter().map(|user| user.name.as_str()).collect();
        assert_eq!(names, ["Ann", "bob"]);
        assert_eq!(listed[1].organizations, 0);
        assert_eq!(listed[1].last_seen, None);
        assert!(link.token.starts_with("pwr_"));
        assert_eq!(link.email, "bob@example.com");
        links::reset_password(&database.pool, &link.token, "a brand new password")
            .await
            .unwrap();
        assert!(matches!(
            reset_link(&database.pool, Uuid::now_v7()).await,
            Err(ServerAdminError::NotFound)
        ));
    }

    #[tokio::test]
    async fn failed_jobs_come_newest_first() {
        let Some(database) = test_database().await else {
            return;
        };
        sqlx::query(
            "INSERT INTO jobs (id, kind, subject, state, attempts, last_error) \
             VALUES ($1, 'ocr', $2, 'failed', 3, 'Tesseract is missing'), \
             ($3, 'ocr', $2, 'done', 1, NULL)",
        )
        .bind(Uuid::now_v7())
        .bind(Uuid::now_v7())
        .bind(Uuid::now_v7())
        .execute(&database.pool)
        .await
        .unwrap();

        let found = failed_jobs(&database.pool).await.unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, "ocr");
        assert_eq!(found[0].last_error.as_deref(), Some("Tesseract is missing"));
    }
}
