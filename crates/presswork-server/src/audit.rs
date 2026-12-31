use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{AuditAction, AuditEvent};
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

const MAX_EVENTS: i64 = 200;

type EventRow = (
    Uuid,
    String,
    Option<Uuid>,
    Option<String>,
    String,
    String,
    SqlTimestamp,
);

pub async fn record<'e>(
    executor: impl PgExecutor<'e>,
    organization_id: Uuid,
    actor_id: Option<Uuid>,
    action: AuditAction,
    subject: &str,
    detail: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_events (id, organization_id, actor_id, actor_name, action, subject, detail) \
         VALUES ($1, $2, $3, (SELECT name FROM users WHERE id = $3), $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(organization_id)
    .bind(actor_id)
    .bind(action.as_str())
    .bind(subject)
    .bind(detail)
    .execute(executor)
    .await?;
    Ok(())
}

pub async fn events(pool: &PgPool, organization_id: Uuid) -> Result<Vec<AuditEvent>, sqlx::Error> {
    let rows: Vec<EventRow> = sqlx::query_as(
        "SELECT id, action, actor_id, actor_name, subject, detail, created_at FROM audit_events \
         WHERE organization_id = $1 ORDER BY created_at DESC, id DESC LIMIT $2",
    )
    .bind(organization_id)
    .bind(MAX_EVENTS)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(
            |(id, action, actor_id, actor_name, subject, detail, created_at)| {
                Some(AuditEvent {
                    id,
                    action: AuditAction::parse(&action)?,
                    actor_id,
                    actor_name,
                    subject,
                    detail,
                    created_at: created_at.to_jiff(),
                })
            },
        )
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::test_database;
    use crate::{accounts, links};

    #[tokio::test]
    async fn the_database_accepts_each_action() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = links::create_organization(&database.pool, "Field Press")
            .await
            .unwrap()
            .id;

        for action in AuditAction::ALL {
            record(&database.pool, press, None, action, "Atlas", "")
                .await
                .unwrap();
        }

        let kept = events(&database.pool, press).await.unwrap();
        assert_eq!(kept.len(), AuditAction::ALL.len());
    }

    #[tokio::test]
    async fn events_come_newest_first_with_the_name_of_the_actor() {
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
        let ann = accounts::create_user(
            &database.pool,
            "ann@example.com",
            "Ann",
            "correct horse battery",
        )
        .await
        .unwrap();

        record(
            &database.pool,
            organization,
            None,
            AuditAction::InviteMade,
            "ann@example.com",
            "administrator",
        )
        .await
        .unwrap();
        record(
            &database.pool,
            organization,
            Some(ann.id),
            AuditAction::RoleChanged,
            "Bob",
            "administrator",
        )
        .await
        .unwrap();
        record(
            &database.pool,
            other,
            Some(ann.id),
            AuditAction::MemberRemoved,
            "Cy",
            "",
        )
        .await
        .unwrap();

        let found = events(&database.pool, organization).await.unwrap();

        let summary: Vec<(AuditAction, Option<&str>, &str)> = found
            .iter()
            .map(|event| {
                (
                    event.action,
                    event.actor_name.as_deref(),
                    event.subject.as_str(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                (AuditAction::RoleChanged, Some("Ann"), "Bob"),
                (AuditAction::InviteMade, None, "ann@example.com"),
            ]
        );
    }
}
