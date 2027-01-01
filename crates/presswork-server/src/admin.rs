use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{OrganizationMember, OrganizationOverview, PendingInvite, Role};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum AdminError {
    #[error("the person is not a member of the organization")]
    NotMember,
    #[error("an organization must keep one administrator or more")]
    LastAdministrator,
    #[error("the organization does not have this role")]
    UnknownRole,
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

type MemberRow = (Uuid, String, String, String, SqlTimestamp, Option<Uuid>);

const MEMBER_SELECT: &str = "SELECT users.id, users.name, users.email, memberships.role, \
     memberships.created_at, member_rights.role_id FROM memberships \
     JOIN users ON users.id = memberships.user_id \
     JOIN member_rights ON member_rights.organization_id = memberships.organization_id \
     AND member_rights.user_id = memberships.user_id \
     WHERE memberships.organization_id = $1";

fn member((id, name, email, role, joined_at, role_id): MemberRow) -> OrganizationMember {
    OrganizationMember {
        id,
        name,
        email,
        role: Role::parse(&role).unwrap_or(Role::Member),
        role_id,
        joined_at: joined_at.to_jiff(),
    }
}

pub async fn members(
    pool: &PgPool,
    organization_id: Uuid,
) -> Result<Vec<OrganizationMember>, AdminError> {
    let rows: Vec<MemberRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{MEMBER_SELECT} ORDER BY lower(users.name), users.id"
    )))
    .bind(organization_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(member).collect())
}

async fn keep_an_administrator(
    connection: &mut sqlx::PgConnection,
    organization_id: Uuid,
    user_id: Uuid,
) -> Result<Role, AdminError> {
    let administrators: Vec<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM memberships WHERE organization_id = $1 AND role = 'administrator' \
         FOR UPDATE",
    )
    .bind(organization_id)
    .fetch_all(&mut *connection)
    .await?;
    let role: Option<String> = sqlx::query_scalar(
        "SELECT role FROM memberships WHERE organization_id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(organization_id)
    .bind(user_id)
    .fetch_optional(&mut *connection)
    .await?;
    let role = role
        .as_deref()
        .and_then(Role::parse)
        .ok_or(AdminError::NotMember)?;
    if administrators == [user_id] {
        return Err(AdminError::LastAdministrator);
    }
    Ok(role)
}

pub(crate) async fn has_role(
    pool: &PgPool,
    organization_id: Uuid,
    role_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM roles WHERE id = $1 AND organization_id = $2)")
        .bind(role_id)
        .bind(organization_id)
        .fetch_one(pool)
        .await
}

/// The name of a role for the audit log.
pub(crate) async fn role_label(
    pool: &PgPool,
    role: Role,
    role_id: Option<Uuid>,
) -> Result<String, AdminError> {
    let name: Option<String> = match role_id.filter(|_| role == Role::Member) {
        Some(id) => {
            sqlx::query_scalar("SELECT name FROM roles WHERE id = $1")
                .bind(id)
                .fetch_optional(pool)
                .await?
        }
        None => None,
    };
    Ok(name.unwrap_or_else(|| role.as_str().to_owned()))
}

/// Without `role_id`, a member keeps the role, and an administrator who becomes a member gets
/// the standard role.
pub async fn change_role(
    pool: &PgPool,
    organization_id: Uuid,
    user_id: Uuid,
    role: Role,
    role_id: Option<Uuid>,
) -> Result<OrganizationMember, AdminError> {
    let role_id = role_id.filter(|_| role == Role::Member);
    if let Some(role_id) = role_id
        && !has_role(pool, organization_id, role_id).await?
    {
        return Err(AdminError::UnknownRole);
    }
    let mut transaction = pool.begin().await?;
    let current = match keep_an_administrator(&mut transaction, organization_id, user_id).await {
        Err(AdminError::LastAdministrator) if role == Role::Administrator => Role::Administrator,
        result => result?,
    };
    if current != role || role_id.is_some() {
        sqlx::query(
            "UPDATE memberships SET role = $3, role_id = $4 \
             WHERE organization_id = $1 AND user_id = $2",
        )
        .bind(organization_id)
        .bind(user_id)
        .bind(role.as_str())
        .bind(role_id)
        .execute(&mut *transaction)
        .await?;
    }
    let row: MemberRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{MEMBER_SELECT} AND memberships.user_id = $2"
    )))
    .bind(organization_id)
    .bind(user_id)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(member(row))
}

pub async fn remove_member(
    pool: &PgPool,
    organization_id: Uuid,
    user_id: Uuid,
) -> Result<OrganizationMember, AdminError> {
    let mut transaction = pool.begin().await?;
    keep_an_administrator(&mut transaction, organization_id, user_id).await?;
    let row: MemberRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{MEMBER_SELECT} AND memberships.user_id = $2"
    )))
    .bind(organization_id)
    .bind(user_id)
    .fetch_one(&mut *transaction)
    .await?;
    sqlx::query(
        "DELETE FROM project_members USING all_projects \
         WHERE all_projects.id = project_members.project_id \
         AND all_projects.organization_id = $1 AND project_members.user_id = $2",
    )
    .bind(organization_id)
    .bind(user_id)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("DELETE FROM memberships WHERE organization_id = $1 AND user_id = $2")
        .bind(organization_id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(member(row))
}

type InviteRow = (Uuid, String, String, SqlTimestamp, Option<Uuid>);

fn pending_invite((id, email, role, expires_at, role_id): InviteRow) -> PendingInvite {
    PendingInvite {
        id,
        email,
        role: Role::parse(&role).unwrap_or(Role::Member),
        role_id,
        expires_at: expires_at.to_jiff(),
    }
}

pub async fn invites(
    pool: &PgPool,
    organization_id: Uuid,
) -> Result<Vec<PendingInvite>, AdminError> {
    let rows: Vec<InviteRow> = sqlx::query_as(
        "SELECT id, email, role, expires_at, role_id FROM invites \
         WHERE organization_id = $1 AND used_at IS NULL AND expires_at > now() \
         ORDER BY created_at, id",
    )
    .bind(organization_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(pending_invite).collect())
}

pub async fn revoke_invite(
    pool: &PgPool,
    organization_id: Uuid,
    invite_id: Uuid,
) -> Result<Option<PendingInvite>, AdminError> {
    let row: Option<InviteRow> = sqlx::query_as(
        "DELETE FROM invites WHERE id = $1 AND organization_id = $2 AND used_at IS NULL \
         RETURNING id, email, role, expires_at, role_id",
    )
    .bind(invite_id)
    .bind(organization_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(pending_invite))
}

pub async fn overview(
    pool: &PgPool,
    organization_id: Uuid,
) -> Result<OrganizationOverview, AdminError> {
    let row: (i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT \
         (SELECT count(*) FROM memberships WHERE organization_id = $1), \
         (SELECT count(*) FROM memberships WHERE organization_id = $1 AND role = 'administrator'), \
         (SELECT count(*) FROM invites WHERE organization_id = $1 AND used_at IS NULL \
            AND expires_at > now()), \
         (SELECT count(*) FROM projects WHERE organization_id = $1), \
         (SELECT count(*) FROM documents JOIN projects ON projects.id = documents.project_id \
            AND documents.deleted_at IS NULL \
            WHERE projects.organization_id = $1), \
         (SELECT count(*) FROM tickets JOIN documents ON documents.id = tickets.document_id \
            JOIN projects ON projects.id = documents.project_id \
            WHERE projects.organization_id = $1 AND tickets.state = 'open'), \
         (SELECT count(*) FROM works WHERE organization_id = $1), \
         count(library_files.id), \
         coalesce(sum(library_files.size), 0)::BIGINT, \
         count(library_files.id) FILTER (WHERE library_files.state IN ('reading', 'recognizing')), \
         count(library_files.id) FILTER (WHERE library_files.state = 'failed') \
         FROM works JOIN editions ON editions.work_id = works.id \
         JOIN library_files ON library_files.edition_id = editions.id \
         WHERE works.organization_id = $1",
    )
    .bind(organization_id)
    .fetch_one(pool)
    .await?;
    let (
        members,
        administrators,
        invites,
        projects,
        documents,
        open_tickets,
        works,
        files,
        file_bytes,
        files_in_progress,
        files_failed,
    ) = row;
    Ok(OrganizationOverview {
        members,
        administrators,
        invites,
        projects,
        documents,
        open_tickets,
        works,
        files,
        file_bytes,
        files_in_progress,
        files_failed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links;
    use crate::links::tests::join as accept_invite;
    use crate::testing::test_database;

    async fn join(pool: &PgPool, organization: Uuid, email: &str, name: &str, role: Role) -> Uuid {
        let (token, _) = links::invite(pool, organization, email, role)
            .await
            .unwrap();
        accept_invite(pool, &token, name, "correct horse battery", "Laptop")
            .await
            .unwrap()
            .user
            .id
    }

    #[tokio::test]
    async fn the_overview_counts_the_organization_only() {
        let Some(database) = test_database().await else {
            return;
        };
        let organization = links::create_organization(&database.pool, "Field Press")
            .await
            .unwrap()
            .id;
        let other = links::create_organization(&database.pool, "Other Press")
            .await
            .unwrap()
            .id;
        let ann = join(
            &database.pool,
            organization,
            "ann@example.com",
            "Ann",
            Role::Administrator,
        )
        .await;
        join(
            &database.pool,
            organization,
            "bob@example.com",
            "Bob",
            Role::Member,
        )
        .await;
        join(
            &database.pool,
            other,
            "cy@example.com",
            "Cy",
            Role::Administrator,
        )
        .await;
        links::invite(
            &database.pool,
            organization,
            "dee@example.com",
            Role::Member,
        )
        .await
        .unwrap();
        let project = crate::work::create_project(&database.pool, organization, "Atlas")
            .await
            .unwrap();
        crate::documents::create_document(&database.pool, project.id, ann, "main.typ")
            .await
            .unwrap();

        let found = overview(&database.pool, organization).await.unwrap();

        assert_eq!(
            found,
            OrganizationOverview {
                members: 2,
                administrators: 1,
                invites: 1,
                projects: 1,
                documents: 1,
                ..OrganizationOverview::default()
            }
        );
    }

    #[tokio::test]
    async fn members_come_in_name_order_with_their_roles_and_email_addresses() {
        let Some(database) = test_database().await else {
            return;
        };
        let organization = links::create_organization(&database.pool, "Field Press")
            .await
            .unwrap()
            .id;
        join(
            &database.pool,
            organization,
            "zoe@example.com",
            "Zoe",
            Role::Administrator,
        )
        .await;
        join(
            &database.pool,
            organization,
            "ann@example.com",
            "ann",
            Role::Member,
        )
        .await;

        let found = members(&database.pool, organization).await.unwrap();

        let names: Vec<(&str, &str, Role)> = found
            .iter()
            .map(|member| (member.name.as_str(), member.email.as_str(), member.role))
            .collect();
        assert_eq!(
            names,
            [
                ("ann", "ann@example.com", Role::Member),
                ("Zoe", "zoe@example.com", Role::Administrator)
            ]
        );
    }

    #[tokio::test]
    async fn the_last_administrator_keeps_the_role_and_the_membership() {
        let Some(database) = test_database().await else {
            return;
        };
        let organization = links::create_organization(&database.pool, "Field Press")
            .await
            .unwrap()
            .id;
        let ann = join(
            &database.pool,
            organization,
            "ann@example.com",
            "Ann",
            Role::Administrator,
        )
        .await;
        let bob = join(
            &database.pool,
            organization,
            "bob@example.com",
            "Bob",
            Role::Member,
        )
        .await;

        let demoted = change_role(&database.pool, organization, ann, Role::Member, None).await;
        let removed = remove_member(&database.pool, organization, ann).await;
        let same = change_role(&database.pool, organization, ann, Role::Administrator, None)
            .await
            .unwrap();

        assert!(matches!(demoted, Err(AdminError::LastAdministrator)));
        assert!(matches!(removed, Err(AdminError::LastAdministrator)));
        assert_eq!(same.role, Role::Administrator);

        let promoted = change_role(&database.pool, organization, bob, Role::Administrator, None)
            .await
            .unwrap();
        assert_eq!(promoted.role, Role::Administrator);
        let removed = remove_member(&database.pool, organization, ann)
            .await
            .unwrap();
        assert_eq!(removed.name, "Ann");
        let left: Vec<Uuid> = members(&database.pool, organization)
            .await
            .unwrap()
            .iter()
            .map(|member| member.id)
            .collect();
        assert_eq!(left, [bob]);
        assert!(matches!(
            remove_member(&database.pool, organization, ann).await,
            Err(AdminError::NotMember)
        ));
    }

    #[tokio::test]
    async fn revoked_and_used_invites_are_not_pending() {
        let Some(database) = test_database().await else {
            return;
        };
        let organization = links::create_organization(&database.pool, "Field Press")
            .await
            .unwrap()
            .id;
        let other = links::create_organization(&database.pool, "Other Press")
            .await
            .unwrap()
            .id;
        join(
            &database.pool,
            organization,
            "ann@example.com",
            "Ann",
            Role::Administrator,
        )
        .await;
        let (_, bob) = links::invite(
            &database.pool,
            organization,
            "bob@example.com",
            Role::Member,
        )
        .await
        .unwrap();
        let (_, cy) = links::invite(
            &database.pool,
            organization,
            "cy@example.com",
            Role::Administrator,
        )
        .await
        .unwrap();

        assert_eq!(
            revoke_invite(&database.pool, other, bob.id).await.unwrap(),
            None
        );
        let revoked = revoke_invite(&database.pool, organization, bob.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(revoked.email, "bob@example.com");

        let pending = invites(&database.pool, organization).await.unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].id, cy.id);
        assert_eq!(pending[0].email, "cy@example.com");
        assert_eq!(pending[0].role, Role::Administrator);
    }
}
