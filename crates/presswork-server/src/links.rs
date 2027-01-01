use jiff_sqlx::Timestamp as SqlTimestamp;
pub use presswork_api::Role;
use presswork_api::Session;
use sqlx::PgPool;
use uuid::Uuid;

use crate::accounts::{self, AccountError, User};
use crate::admin;
use crate::sessions::{self, SessionError};

pub const INVITE_PREFIX: &str = "pwi_";
pub const RESET_PREFIX: &str = "pwr_";
const INVITE_DAYS: i32 = 7;
const RESET_HOURS: i32 = 24;
const MAX_ORGANIZATION_NAME_CHARACTERS: usize = 200;

#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    #[error("the link is not valid: it was used, it expired, or it does not exist")]
    NotValid,
    #[error("no user has this email address")]
    UnknownUser,
    #[error("an organization name must have 1 to 200 characters")]
    InvalidName,
    #[error("the organization does not have this role")]
    UnknownRole,
    #[error(transparent)]
    Account(#[from] AccountError),
    #[error(transparent)]
    Session(#[from] SessionError),
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Organization {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invite {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub email: String,
    pub role: Role,
    pub expires_at: jiff::Timestamp,
}

#[derive(Debug, Clone)]
pub struct Accepted {
    pub user: User,
    pub organization_id: Uuid,
    pub role: Role,
    pub session_token: String,
    pub session: Session,
}

pub async fn create_organization(pool: &PgPool, name: &str) -> Result<Organization, LinkError> {
    let name = name.trim();
    if !(1..=MAX_ORGANIZATION_NAME_CHARACTERS).contains(&name.chars().count()) {
        return Err(LinkError::InvalidName);
    }
    let organization = Organization {
        id: Uuid::now_v7(),
        name: name.to_owned(),
    };
    let mut transaction = pool.begin().await?;
    sqlx::query("INSERT INTO organizations (id, name) VALUES ($1, $2)")
        .bind(organization.id)
        .bind(&organization.name)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("SELECT add_ready_roles($1)")
        .bind(organization.id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(organization)
}

pub async fn invite(
    pool: &PgPool,
    organization_id: Uuid,
    email: &str,
    role: Role,
) -> Result<(String, Invite), LinkError> {
    invite_to_role(pool, organization_id, email, role, None).await
}

/// Makes an invite for a role of the organization. Without one, a member gets the standard role.
pub async fn invite_to_role(
    pool: &PgPool,
    organization_id: Uuid,
    email: &str,
    role: Role,
    role_id: Option<Uuid>,
) -> Result<(String, Invite), LinkError> {
    let email = accounts::parse_email(email)?;
    let role_id = role_id.filter(|_| role == Role::Member);
    if let Some(role_id) = role_id
        && !admin::has_role(pool, organization_id, role_id).await?
    {
        return Err(LinkError::UnknownRole);
    }
    let token = sessions::random_token(INVITE_PREFIX)?;
    let id = Uuid::now_v7();
    let expires_at: SqlTimestamp = sqlx::query_scalar(
        "INSERT INTO invites \
         (id, organization_id, email, role, token_hash, expires_at, role_id) \
         VALUES ($1, $2, $3, $4, $5, now() + make_interval(days => $6), $7) \
         RETURNING expires_at",
    )
    .bind(id)
    .bind(organization_id)
    .bind(email)
    .bind(role.as_str())
    .bind(sessions::token_hash(&token))
    .bind(INVITE_DAYS)
    .bind(role_id)
    .fetch_one(pool)
    .await?;
    let invite = Invite {
        id,
        organization_id,
        email: email.to_owned(),
        role,
        expires_at: expires_at.to_jiff(),
    };
    Ok((token, invite))
}

/// The email address of an invite that a person can accept.
pub(crate) async fn invited(pool: &PgPool, token: &str) -> Result<String, LinkError> {
    sqlx::query_scalar(
        "SELECT email FROM invites \
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(sessions::token_hash(token))
    .fetch_optional(pool)
    .await?
    .ok_or(LinkError::NotValid)
}

/// The person who accepts an invite. A known user must sign in before this.
#[derive(Debug, Clone)]
pub(crate) enum Joiner<'a> {
    Known(User),
    New { name: &'a str, password: &'a str },
}

pub(crate) async fn accept_invite(
    pool: &PgPool,
    token: &str,
    joiner: Joiner<'_>,
    device: &str,
) -> Result<Accepted, LinkError> {
    let mut transaction = pool.begin().await?;
    let row: Option<(Uuid, Uuid, String, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, organization_id, email, role, role_id FROM invites \
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now() FOR UPDATE",
    )
    .bind(sessions::token_hash(token))
    .fetch_optional(&mut *transaction)
    .await?;
    let Some((invite_id, organization_id, email, role, role_id)) = row else {
        return Err(LinkError::NotValid);
    };
    let user = match joiner {
        Joiner::Known(user) if user.email.to_lowercase() == email.to_lowercase() => user,
        Joiner::Known(_) => return Err(LinkError::NotValid),
        Joiner::New { name, password } => {
            accounts::create_user(&mut *transaction, &email, name, password).await?
        }
    };
    // An invite can give the administrator role to a member, but it never takes it away.
    let role: String = sqlx::query_scalar(
        "INSERT INTO memberships (organization_id, user_id, role, role_id) \
         VALUES ($1, $2, $3, $4) \
         ON CONFLICT (organization_id, user_id) DO UPDATE SET role = CASE \
         WHEN memberships.role = 'administrator' THEN memberships.role \
         ELSE EXCLUDED.role END, \
         role_id = COALESCE(EXCLUDED.role_id, memberships.role_id) RETURNING role",
    )
    .bind(organization_id)
    .bind(user.id)
    .bind(&role)
    .bind(role_id)
    .fetch_one(&mut *transaction)
    .await?;
    let role = Role::parse(&role).ok_or(LinkError::NotValid)?;
    sqlx::query("UPDATE invites SET used_at = now() WHERE id = $1")
        .bind(invite_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    let (session_token, session) = sessions::start(pool, user.id, device).await?;
    Ok(Accepted {
        user,
        organization_id,
        role,
        session_token,
        session,
    })
}

pub async fn role(
    pool: &PgPool,
    organization_id: Uuid,
    user_id: Uuid,
) -> Result<Option<Role>, LinkError> {
    let role: Option<String> = sqlx::query_scalar(
        "SELECT role FROM memberships WHERE organization_id = $1 AND user_id = $2",
    )
    .bind(organization_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(role.as_deref().and_then(Role::parse))
}

pub(crate) async fn organization_name(
    pool: &PgPool,
    id: Uuid,
) -> Result<Option<String>, LinkError> {
    Ok(
        sqlx::query_scalar("SELECT name FROM organizations WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn reset_link(pool: &PgPool, email: &str) -> Result<String, LinkError> {
    Ok(reset_for(pool, email).await?.0)
}

pub async fn reset_for(pool: &PgPool, email: &str) -> Result<(String, User), LinkError> {
    let user = accounts::find_user(pool, email)
        .await?
        .ok_or(LinkError::UnknownUser)?;
    let token = sessions::random_token(RESET_PREFIX)?;
    sqlx::query(
        "INSERT INTO password_resets (id, user_id, token_hash, expires_at) \
         VALUES ($1, $2, $3, now() + make_interval(hours => $4))",
    )
    .bind(Uuid::now_v7())
    .bind(user.id)
    .bind(sessions::token_hash(&token))
    .bind(RESET_HOURS)
    .execute(pool)
    .await?;
    Ok((token, user))
}

/// Gives the user whose password changed. All sessions and tokens of the user ended.
pub async fn reset_password(pool: &PgPool, token: &str, password: &str) -> Result<Uuid, LinkError> {
    accounts::check_password(password)?;
    let mut transaction = pool.begin().await?;
    let row: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, user_id FROM password_resets \
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now() FOR UPDATE",
    )
    .bind(sessions::token_hash(token))
    .fetch_optional(&mut *transaction)
    .await?;
    let Some((reset_id, user_id)) = row else {
        return Err(LinkError::NotValid);
    };
    let hash = accounts::hash_in_background(password).await?;
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
        .bind(&hash)
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("UPDATE password_resets SET used_at = now() WHERE id = $1")
        .bind(reset_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("DELETE FROM access_tokens WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(user_id)
}

#[cfg(test)]
pub(crate) mod tests {
    use sqlx::AssertSqlSafe;

    use super::*;
    use crate::accounts::{authenticate, create_user};
    use crate::testing::test_database;

    const PASSWORD: &str = "correct horse battery";
    const OTHER_PASSWORD: &str = "another good password";

    /// Accepts an invite as the route does it.
    pub(crate) async fn join(
        pool: &PgPool,
        token: &str,
        name: &str,
        password: &str,
        device: &str,
    ) -> Result<Accepted, LinkError> {
        let email = invited(pool, token).await?;
        let joiner = match accounts::find_user(pool, &email).await? {
            Some(_) => Joiner::Known(authenticate(pool, &email, password).await?),
            None => Joiner::New { name, password },
        };
        accept_invite(pool, token, joiner, device).await
    }

    async fn expire(pool: &PgPool, table: &str) {
        sqlx::query(AssertSqlSafe(format!(
            "UPDATE {table} SET expires_at = now() - interval '1 second'"
        )))
        .execute(pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn an_invite_makes_a_signed_in_member() {
        let Some(database) = test_database().await else {
            return;
        };
        let organization = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let (token, invite) = invite(
            &database.pool,
            organization.id,
            "bob@example.com",
            Role::Member,
        )
        .await
        .unwrap();

        let accepted = join(&database.pool, &token, "Bob", PASSWORD, "Laptop")
            .await
            .unwrap();

        assert!(token.starts_with(INVITE_PREFIX));
        assert_eq!(invite.email, "bob@example.com");
        assert_eq!(accepted.organization_id, organization.id);
        assert_eq!(accepted.role, Role::Member);
        assert_eq!(
            role(&database.pool, organization.id, accepted.user.id)
                .await
                .unwrap(),
            Some(Role::Member)
        );
        let signed = sessions::find(&database.pool, &accepted.session_token)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(signed.user_id, accepted.user.id);
    }

    #[tokio::test]
    async fn an_invite_works_one_time() {
        let Some(database) = test_database().await else {
            return;
        };
        let organization = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let (token, _) = invite(
            &database.pool,
            organization.id,
            "bob@example.com",
            Role::Member,
        )
        .await
        .unwrap();
        join(&database.pool, &token, "Bob", PASSWORD, "Laptop")
            .await
            .unwrap();

        let second = join(&database.pool, &token, "Bob", PASSWORD, "Phone").await;

        assert!(matches!(second, Err(LinkError::NotValid)));
    }

    #[tokio::test]
    async fn an_expired_invite_does_not_work() {
        let Some(database) = test_database().await else {
            return;
        };
        let organization = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let (token, _) = invite(
            &database.pool,
            organization.id,
            "bob@example.com",
            Role::Member,
        )
        .await
        .unwrap();
        expire(&database.pool, "invites").await;

        let result = join(&database.pool, &token, "Bob", PASSWORD, "Laptop").await;

        assert!(matches!(result, Err(LinkError::NotValid)));
    }

    #[tokio::test]
    async fn an_invite_for_a_known_user_needs_their_password() {
        let Some(database) = test_database().await else {
            return;
        };
        let bob = create_user(&database.pool, "bob@example.com", "Bob", PASSWORD)
            .await
            .unwrap();
        let organization = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let (token, _) = invite(
            &database.pool,
            organization.id,
            "Bob@Example.com",
            Role::Administrator,
        )
        .await
        .unwrap();

        let wrong = join(&database.pool, &token, "Bob", OTHER_PASSWORD, "Laptop").await;
        assert!(matches!(
            wrong,
            Err(LinkError::Account(AccountError::WrongCredentials))
        ));

        let accepted = join(&database.pool, &token, "Bob", PASSWORD, "Laptop")
            .await
            .unwrap();
        assert_eq!(accepted.user.id, bob.id);
        assert_eq!(
            role(&database.pool, organization.id, bob.id).await.unwrap(),
            Some(Role::Administrator)
        );
    }

    #[tokio::test]
    async fn an_invite_never_takes_the_administrator_role_away() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap().id;
        let mut roles = Vec::new();

        for given in [Role::Member, Role::Administrator, Role::Member] {
            let (token, _) = invite(pool, press, "bob@example.com", given).await.unwrap();
            let accepted = join(pool, &token, "Bob", PASSWORD, "Laptop").await.unwrap();
            assert_eq!(
                role(pool, press, accepted.user.id).await.unwrap(),
                Some(accepted.role)
            );
            roles.push(accepted.role);
        }

        assert_eq!(
            roles,
            [Role::Member, Role::Administrator, Role::Administrator]
        );
    }

    #[tokio::test]
    async fn an_invite_is_only_for_the_user_with_its_email_address() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let eve = create_user(pool, "eve@example.com", "Eve", PASSWORD)
            .await
            .unwrap();
        let press = create_organization(pool, "Field Press").await.unwrap().id;
        let (token, _) = invite(pool, press, "bob@example.com", Role::Member)
            .await
            .unwrap();

        let result = accept_invite(pool, &token, Joiner::Known(eve), "Laptop").await;

        assert!(matches!(result, Err(LinkError::NotValid)));
    }

    #[tokio::test]
    async fn a_password_reset_sets_a_new_password_and_ends_the_sessions() {
        let Some(database) = test_database().await else {
            return;
        };
        let ann = create_user(&database.pool, "ann@example.com", "Ann", PASSWORD)
            .await
            .unwrap();
        let (session_token, _) = sessions::start(&database.pool, ann.id, "Laptop")
            .await
            .unwrap();
        let (access_token, _) = crate::access_tokens::create(&database.pool, ann.id, "CI", None)
            .await
            .unwrap();
        let token = reset_link(&database.pool, "ANN@example.com").await.unwrap();

        reset_password(&database.pool, &token, OTHER_PASSWORD)
            .await
            .unwrap();

        assert!(token.starts_with(RESET_PREFIX));
        assert!(
            authenticate(&database.pool, "ann@example.com", OTHER_PASSWORD)
                .await
                .is_ok()
        );
        assert!(
            authenticate(&database.pool, "ann@example.com", PASSWORD)
                .await
                .is_err()
        );
        assert_eq!(
            sessions::find(&database.pool, &session_token)
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            crate::access_tokens::find(&database.pool, &access_token)
                .await
                .unwrap(),
            None
        );
        assert!(matches!(
            reset_password(&database.pool, &token, PASSWORD).await,
            Err(LinkError::NotValid)
        ));
    }

    #[tokio::test]
    async fn a_reset_link_needs_a_known_user() {
        let Some(database) = test_database().await else {
            return;
        };

        assert!(matches!(
            reset_link(&database.pool, "nobody@example.com").await,
            Err(LinkError::UnknownUser)
        ));
    }
}
