use std::collections::HashMap;

use jiff::Timestamp;
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::live::ChatMessage;
use presswork_api::{
    AnnotationNotice, ChatNotice, Notification, NotificationKind, Permission, PermissionAnswer,
    PermissionNotice, ProofNotice, TaskNotice, Ticket,
};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::tickets::Changed;

pub const INBOX: i64 = 200;
const MAX_EXCERPT_CHARACTERS: usize = 200;

const NOTIFICATION_SELECT: &str = "SELECT notifications.id, notifications.kind, \
     notifications.ticket_id, tickets.document_id, documents.project_id, documents.path, \
     tickets.quote, notifications.actor_id, COALESCE(actor.name, ''), \
     COALESCE(ticket_comments.text, ''), notifications.created_at, \
     notifications.read_at IS NOT NULL \
     FROM notifications \
     JOIN tickets ON tickets.id = notifications.ticket_id \
     JOIN documents ON documents.id = tickets.document_id \
     JOIN projects ON projects.id = documents.project_id \
     JOIN memberships ON memberships.organization_id = projects.organization_id \
     AND memberships.user_id = notifications.user_id \
     LEFT JOIN users actor ON actor.id = notifications.actor_id \
     LEFT JOIN ticket_comments ON ticket_comments.id = notifications.comment_id";

type NotificationRow = (
    Uuid,
    String,
    Uuid,
    Uuid,
    Uuid,
    String,
    String,
    Option<Uuid>,
    String,
    String,
    SqlTimestamp,
    bool,
);

fn notification(row: NotificationRow) -> Option<Notification> {
    let (
        id,
        kind,
        ticket_id,
        document_id,
        project_id,
        path,
        quote,
        actor_id,
        actor,
        text,
        at,
        read,
    ) = row;
    Some(Notification {
        id,
        kind: NotificationKind::parse(&kind)?,
        ticket_id,
        document_id,
        project_id,
        path,
        quote,
        actor_id,
        actor_name: actor,
        excerpt: excerpt(&text),
        created_at: at.to_jiff(),
        read,
        chat: None,
        task: None,
        proof: None,
        annotation: None,
        permission: None,
    })
}

pub(crate) fn excerpt(text: &str) -> String {
    let mut characters = text.chars();
    let mut short: String = characters.by_ref().take(MAX_EXCERPT_CHARACTERS).collect();
    if characters.next().is_some() {
        short.push('…');
    }
    short
}

pub(crate) fn for_comment(
    ticket: &Ticket,
    actor: Uuid,
    mentioned: &[Uuid],
) -> Vec<(Uuid, NotificationKind)> {
    let participants = ticket
        .created_by
        .into_iter()
        .chain(ticket.assignee.as_ref().map(|person| person.id))
        .chain(
            ticket
                .comments
                .iter()
                .filter_map(|comment| comment.author_id),
        );
    recipients(participants, actor, mentioned)
}

pub(crate) fn recipients(
    participants: impl IntoIterator<Item = Uuid>,
    actor: Uuid,
    mentioned: &[Uuid],
) -> Vec<(Uuid, NotificationKind)> {
    let mut found: Vec<(Uuid, NotificationKind)> = mentioned
        .iter()
        .filter(|person| **person != actor)
        .map(|person| (*person, NotificationKind::Mentioned))
        .collect();
    for person in participants {
        if person != actor && !found.iter().any(|(known, _)| *known == person) {
            found.push((person, NotificationKind::Replied));
        }
    }
    found
}

pub(crate) fn for_change(changed: &Changed, actor: Uuid) -> Option<Uuid> {
    let assignee = changed.ticket.assignee.as_ref().map(|person| person.id);
    new_assignee(assignee, changed.previous_assignee, actor)
}

pub(crate) fn new_assignee(
    assignee: Option<Uuid>,
    previous: Option<Uuid>,
    actor: Uuid,
) -> Option<Uuid> {
    assignee.filter(|person| *person != actor && previous != Some(*person))
}

async fn store(
    pool: &PgPool,
    insert: &'static str,
    object: Uuid,
    comment: Option<Uuid>,
    actor: Uuid,
    recipients: &[(Uuid, NotificationKind)],
) -> Result<HashMap<Uuid, Uuid>, sqlx::Error> {
    let mut users = HashMap::with_capacity(recipients.len());
    let mut transaction = pool.begin().await?;
    for (user, kind) in recipients {
        let id = Uuid::now_v7();
        users.insert(id, *user);
        sqlx::query(insert)
            .bind(id)
            .bind(user)
            .bind(kind.as_str())
            .bind(object)
            .bind(comment)
            .bind(actor)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(users)
}

pub async fn notify(
    pool: &PgPool,
    ticket_id: Uuid,
    comment_id: Option<Uuid>,
    actor: Uuid,
    recipients: &[(Uuid, NotificationKind)],
) -> Result<Vec<(Uuid, Notification)>, sqlx::Error> {
    if recipients.is_empty() {
        return Ok(Vec::new());
    }
    let insert = "INSERT INTO notifications (id, user_id, kind, ticket_id, comment_id, actor_id) \
                  VALUES ($1, $2, $3, $4, $5, $6)";
    let users = store(pool, insert, ticket_id, comment_id, actor, recipients).await?;
    let ids: Vec<Uuid> = users.keys().copied().collect();
    let rows: Vec<NotificationRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{NOTIFICATION_SELECT} WHERE notifications.id = ANY($1) ORDER BY notifications.id"
    )))
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(notification)
        .filter_map(|found| Some((*users.get(&found.id)?, found)))
        .collect())
}

const CHAT_SELECT: &str = "SELECT notifications.id, notifications.actor_id, \
     COALESCE(actor.name, ''), chat_messages.text, notifications.created_at, \
     notifications.read_at IS NOT NULL, chat_channels.organization_id, chat_channels.id, \
     CASE WHEN chat_channels.direct THEN COALESCE(actor.name, '') ELSE chat_channels.name END, \
     chat_messages.id, notifications.kind, chat_messages.reply_to \
     FROM notifications \
     JOIN chat_messages ON chat_messages.id = notifications.message_id \
     JOIN chat_channels ON chat_channels.id = chat_messages.channel_id \
     JOIN memberships ON memberships.organization_id = chat_channels.organization_id \
     AND memberships.user_id = notifications.user_id \
     AND (NOT (chat_channels.direct OR chat_channels.private) OR EXISTS (\
         SELECT 1 FROM chat_channel_members \
         WHERE chat_channel_members.channel_id = chat_channels.id \
         AND chat_channel_members.user_id = notifications.user_id)) \
     LEFT JOIN users actor ON actor.id = notifications.actor_id";

type ChatRow = (
    Uuid,
    Option<Uuid>,
    String,
    String,
    SqlTimestamp,
    bool,
    Uuid,
    Uuid,
    String,
    Uuid,
    String,
    Option<Uuid>,
);

fn chat_notification(row: ChatRow) -> Option<Notification> {
    let (
        id,
        actor_id,
        actor,
        text,
        at,
        read,
        organization,
        channel,
        channel_name,
        message,
        kind,
        thread,
    ) = row;
    Some(Notification {
        id,
        kind: NotificationKind::parse(&kind)?,
        ticket_id: Uuid::nil(),
        document_id: Uuid::nil(),
        project_id: Uuid::nil(),
        path: String::new(),
        quote: String::new(),
        actor_id,
        actor_name: actor,
        excerpt: excerpt(&text),
        created_at: at.to_jiff(),
        read,
        chat: Some(ChatNotice {
            organization,
            channel,
            channel_name,
            message,
            thread,
        }),
        task: None,
        proof: None,
        annotation: None,
        permission: None,
    })
}

pub(crate) fn for_chat(
    thread: impl IntoIterator<Item = Uuid>,
    author: Uuid,
    mentioned: &[Uuid],
) -> Vec<(Uuid, NotificationKind)> {
    let mut found = recipients(thread, author, mentioned);
    for (_, kind) in &mut found {
        if *kind == NotificationKind::Mentioned {
            *kind = NotificationKind::ChatMentioned;
        }
    }
    found
}

pub async fn notify_chat(
    pool: &PgPool,
    message: &ChatMessage,
    recipients: &[(Uuid, NotificationKind)],
) -> Result<Vec<(Uuid, Notification)>, sqlx::Error> {
    if recipients.is_empty() {
        return Ok(Vec::new());
    }
    let mut users = HashMap::with_capacity(recipients.len());
    let mut transaction = pool.begin().await?;
    for (user, kind) in recipients {
        let id = Uuid::now_v7();
        users.insert(id, *user);
        sqlx::query(
            "INSERT INTO notifications (id, user_id, kind, message_id, actor_id) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(user)
        .bind(kind.as_str())
        .bind(message.id)
        .bind(message.author)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    let ids: Vec<Uuid> = users.keys().copied().collect();
    let rows: Vec<ChatRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{CHAT_SELECT} WHERE notifications.id = ANY($1) ORDER BY notifications.id"
    )))
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(chat_notification)
        .filter_map(|found| Some((*users.get(&found.id)?, found)))
        .collect())
}

const TASK_SELECT: &str = "SELECT notifications.id, notifications.actor_id, \
     COALESCE(actor.name, ''), notifications.created_at, notifications.read_at IS NOT NULL, \
     projects.id, projects.organization_id, projects.name, tasks.id, tasks.number, tasks.title, \
     notifications.kind, COALESCE(task_comments.text, '') \
     FROM notifications \
     JOIN tasks ON tasks.id = notifications.task_id \
     JOIN projects ON projects.id = tasks.project_id \
     JOIN memberships ON memberships.organization_id = projects.organization_id \
     AND memberships.user_id = notifications.user_id \
     LEFT JOIN users actor ON actor.id = notifications.actor_id \
     LEFT JOIN task_comments ON task_comments.id = notifications.task_comment_id";

type TaskNoticeRow = (
    Uuid,
    Option<Uuid>,
    String,
    SqlTimestamp,
    bool,
    Uuid,
    Uuid,
    String,
    Uuid,
    i64,
    String,
    String,
    String,
);

fn task_notification(row: TaskNoticeRow) -> Option<Notification> {
    let (
        id,
        actor_id,
        actor,
        at,
        read,
        project,
        organization,
        project_name,
        task,
        number,
        title,
        kind,
        text,
    ) = row;
    Some(Notification {
        id,
        kind: NotificationKind::parse(&kind)?,
        ticket_id: Uuid::nil(),
        document_id: Uuid::nil(),
        project_id: project,
        path: String::new(),
        quote: String::new(),
        actor_id,
        actor_name: actor,
        excerpt: excerpt(&text),
        created_at: at.to_jiff(),
        read,
        chat: None,
        proof: None,
        annotation: None,
        permission: None,
        task: Some(TaskNotice {
            organization,
            project_name,
            task,
            number,
            title,
        }),
    })
}

pub async fn notify_task(
    pool: &PgPool,
    task_id: Uuid,
    comment_id: Option<Uuid>,
    actor: Uuid,
    recipients: &[(Uuid, NotificationKind)],
) -> Result<Vec<(Uuid, Notification)>, sqlx::Error> {
    if recipients.is_empty() {
        return Ok(Vec::new());
    }
    let insert = "INSERT INTO notifications (id, user_id, kind, task_id, task_comment_id, \
                  actor_id) VALUES ($1, $2, $3, $4, $5, $6)";
    let users = store(pool, insert, task_id, comment_id, actor, recipients).await?;
    let ids: Vec<Uuid> = users.keys().copied().collect();
    let rows: Vec<TaskNoticeRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{TASK_SELECT} WHERE notifications.id = ANY($1) ORDER BY notifications.id"
    )))
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(task_notification)
        .filter_map(|found| Some((*users.get(&found.id)?, found)))
        .collect())
}

const PROOF_SELECT: &str = "SELECT notifications.id, proof_comments.author_name, \
     notifications.created_at, notifications.read_at IS NOT NULL, projects.id, projects.name, \
     proofs.id, proofs.title, proof_comments.page, proof_comments.text \
     FROM notifications \
     JOIN proof_comments ON proof_comments.id = notifications.proof_comment_id \
     JOIN proofs ON proofs.id = proof_comments.proof_id \
     JOIN projects ON projects.id = proofs.project_id \
     JOIN memberships ON memberships.organization_id = projects.organization_id \
     AND memberships.user_id = notifications.user_id";

type ProofNoticeRow = (
    Uuid,
    String,
    SqlTimestamp,
    bool,
    Uuid,
    String,
    Uuid,
    String,
    i32,
    String,
);

fn proof_notification(row: ProofNoticeRow) -> Notification {
    let (id, actor_name, at, read, project_id, project_name, proof, title, page, text) = row;
    Notification {
        id,
        kind: NotificationKind::Replied,
        ticket_id: Uuid::nil(),
        document_id: Uuid::nil(),
        project_id,
        path: String::new(),
        quote: String::new(),
        actor_id: None,
        actor_name,
        excerpt: excerpt(&text),
        created_at: at.to_jiff(),
        read,
        chat: None,
        task: None,
        proof: Some(ProofNotice {
            project_name,
            proof,
            title,
            page,
        }),
        annotation: None,
        permission: None,
    }
}

pub(crate) async fn notify_proof(
    pool: &PgPool,
    comment: Uuid,
) -> Result<Option<(Uuid, Notification)>, sqlx::Error> {
    let user: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO notifications (id, user_id, kind, proof_comment_id) \
         SELECT $1, proofs.created_by, $2, new.id FROM proof_comments new \
         JOIN proofs ON proofs.id = new.proof_id \
         WHERE new.id = $3 AND proofs.created_by IS NOT NULL AND NOT EXISTS (\
             SELECT 1 FROM notifications \
             JOIN proof_comments known ON known.id = notifications.proof_comment_id \
             WHERE known.proof_id = new.proof_id AND known.author_name = new.author_name \
             AND notifications.read_at IS NULL) \
         RETURNING user_id",
    )
    .bind(Uuid::now_v7())
    .bind(NotificationKind::Replied.as_str())
    .bind(comment)
    .fetch_optional(pool)
    .await?;
    let Some(user) = user else {
        return Ok(None);
    };
    let row: Option<ProofNoticeRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PROOF_SELECT} WHERE notifications.proof_comment_id = $1"
    )))
    .bind(comment)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| (user, proof_notification(row))))
}

const ANNOTATION_SELECT: &str = "SELECT notifications.id, notifications.kind, \
     notifications.actor_id, COALESCE(actor.name, ''), notifications.created_at, \
     notifications.read_at IS NOT NULL, works.organization_id, works.id, editions.id, \
     annotations.id, works.title, annotations.page, annotations.quote, annotation_replies.text \
     FROM notifications \
     JOIN annotation_replies ON annotation_replies.id = notifications.annotation_reply_id \
     JOIN annotations ON annotations.id = annotation_replies.annotation_id \
     AND (annotations.shared OR annotations.author_id = notifications.user_id) \
     JOIN editions ON editions.id = annotations.edition_id \
     JOIN works ON works.id = editions.work_id \
     JOIN memberships ON memberships.organization_id = works.organization_id \
     AND memberships.user_id = notifications.user_id \
     LEFT JOIN users actor ON actor.id = notifications.actor_id";

type AnnotationNoticeRow = (
    Uuid,
    String,
    Option<Uuid>,
    String,
    SqlTimestamp,
    bool,
    Uuid,
    Uuid,
    Uuid,
    Uuid,
    String,
    i32,
    String,
    String,
);

fn annotation_notification(row: AnnotationNoticeRow) -> Option<Notification> {
    let (
        id,
        kind,
        actor_id,
        actor_name,
        at,
        read,
        organization,
        work,
        edition,
        annotation,
        title,
        page,
        quote,
        text,
    ) = row;
    Some(Notification {
        id,
        kind: NotificationKind::parse(&kind)?,
        ticket_id: Uuid::nil(),
        document_id: Uuid::nil(),
        project_id: Uuid::nil(),
        path: String::new(),
        quote: excerpt(&quote),
        actor_id,
        actor_name,
        excerpt: excerpt(&text),
        created_at: at.to_jiff(),
        read,
        chat: None,
        task: None,
        proof: None,
        annotation: Some(AnnotationNotice {
            organization,
            work,
            edition,
            annotation,
            title,
            page: u32::try_from(page).unwrap_or(1),
        }),
        permission: None,
    })
}

const PERMISSION_SELECT: &str = "SELECT notifications.id, notifications.kind, \
     notifications.actor_id, COALESCE(actor.name, ''), notifications.created_at, \
     notifications.read_at IS NOT NULL, projects.id, projects.organization_id, projects.name, \
     permission_requests.id, permission_requests.permission, permission_requests.reason, \
     permission_requests.answer \
     FROM notifications \
     JOIN permission_requests ON permission_requests.id = notifications.permission_request_id \
     JOIN projects ON projects.id = permission_requests.project_id \
     JOIN memberships ON memberships.organization_id = projects.organization_id \
     AND memberships.user_id = notifications.user_id \
     AND (notifications.kind = 'permission_answered' OR memberships.role = 'administrator') \
     LEFT JOIN users actor ON actor.id = notifications.actor_id";

type PermissionNoticeRow = (
    Uuid,
    String,
    Option<Uuid>,
    String,
    SqlTimestamp,
    bool,
    Uuid,
    Uuid,
    String,
    Uuid,
    String,
    String,
    Option<String>,
);

fn permission_notification(row: PermissionNoticeRow) -> Option<Notification> {
    let (
        id,
        kind,
        actor_id,
        actor_name,
        at,
        read,
        project_id,
        organization,
        project_name,
        request,
        permission,
        reason,
        answer,
    ) = row;
    Some(Notification {
        id,
        kind: NotificationKind::parse(&kind)?,
        ticket_id: Uuid::nil(),
        document_id: Uuid::nil(),
        project_id,
        path: String::new(),
        quote: String::new(),
        actor_id,
        actor_name,
        excerpt: excerpt(&reason),
        created_at: at.to_jiff(),
        read,
        chat: None,
        task: None,
        proof: None,
        annotation: None,
        permission: Some(PermissionNotice {
            organization,
            project_name,
            request,
            permission: Permission::parse(&permission),
            answer: answer.as_deref().and_then(PermissionAnswer::parse),
        }),
    })
}

pub(crate) async fn notify_permission(
    pool: &PgPool,
    request: Uuid,
    actor: Uuid,
    kind: NotificationKind,
    recipients: &[Uuid],
) -> Result<Vec<(Uuid, Notification)>, sqlx::Error> {
    let new: Vec<Uuid> = recipients.iter().map(|_| Uuid::now_v7()).collect();
    sqlx::query(
        "INSERT INTO notifications (id, user_id, kind, permission_request_id, actor_id) \
         SELECT new.id, new.user_id, $3, $4, $5 \
         FROM unnest($1::uuid[], $2::uuid[]) AS new (id, user_id)",
    )
    .bind(&new)
    .bind(recipients)
    .bind(kind.as_str())
    .bind(request)
    .bind(actor)
    .execute(pool)
    .await?;
    let rows: Vec<PermissionNoticeRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PERMISSION_SELECT} WHERE notifications.id = ANY($1) ORDER BY notifications.id"
    )))
    .bind(&new)
    .fetch_all(pool)
    .await?;
    let users: HashMap<Uuid, Uuid> = new.into_iter().zip(recipients.iter().copied()).collect();
    Ok(rows
        .into_iter()
        .filter_map(permission_notification)
        .filter_map(|found| Some((*users.get(&found.id)?, found)))
        .collect())
}

pub(crate) async fn notify_annotation(
    pool: &PgPool,
    reply: Uuid,
    actor: Uuid,
    recipients: &[(Uuid, NotificationKind)],
) -> Result<Vec<(Uuid, Notification)>, sqlx::Error> {
    let mut found = Vec::with_capacity(recipients.len());
    for (user, kind) in recipients {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO notifications (id, user_id, kind, annotation_reply_id, actor_id) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(user)
        .bind(kind.as_str())
        .bind(reply)
        .bind(actor)
        .execute(pool)
        .await?;
        let row: Option<AnnotationNoticeRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{ANNOTATION_SELECT} WHERE notifications.id = $1"
        )))
        .bind(id)
        .fetch_optional(pool)
        .await?;
        found.extend(
            row.and_then(annotation_notification)
                .map(|notification| (*user, notification)),
        );
    }
    Ok(found)
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each field is a parameter of the address"
)]
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct InboxQuery {
    #[serde(default)]
    pub chat: bool,
    #[serde(default)]
    pub tasks: bool,
    #[serde(default)]
    pub proofs: bool,
    #[serde(default)]
    pub library: bool,
    #[serde(default)]
    pub permissions: bool,
}

pub async fn inbox(
    pool: &PgPool,
    user: Uuid,
    query: InboxQuery,
) -> Result<Vec<Notification>, sqlx::Error> {
    let mut found = select(pool, user, query, None).await?;
    found.truncate(usize::try_from(INBOX).unwrap_or(usize::MAX));
    Ok(found)
}

/// The notifications before `before` that the person did not read, and that no email had.
pub(crate) async fn waiting(
    pool: &PgPool,
    user: Uuid,
    before: Timestamp,
) -> Result<Vec<Notification>, sqlx::Error> {
    let all = InboxQuery {
        chat: true,
        tasks: true,
        proofs: true,
        library: true,
        permissions: true,
    };
    let mut found = select(pool, user, all, Some(before)).await?;
    found.reverse();
    Ok(found)
}

/// The newest notification is first.
async fn select(
    pool: &PgPool,
    user: Uuid,
    query: InboxQuery,
    waits_since: Option<Timestamp>,
) -> Result<Vec<Notification>, sqlx::Error> {
    let of = Of {
        pool,
        user,
        waits_since,
    };
    let tickets = of.rows(NOTIFICATION_SELECT).await?;
    let mut found: Vec<Notification> = tickets.into_iter().filter_map(notification).collect();
    if query.chat {
        let rows = of.rows(CHAT_SELECT).await?;
        found.extend(rows.into_iter().filter_map(chat_notification));
    }
    if query.tasks {
        let rows = of.rows(TASK_SELECT).await?;
        found.extend(rows.into_iter().filter_map(task_notification));
    }
    if query.proofs {
        let rows = of.rows(PROOF_SELECT).await?;
        found.extend(rows.into_iter().map(proof_notification));
    }
    if query.library {
        let rows = of.rows(ANNOTATION_SELECT).await?;
        found.extend(rows.into_iter().filter_map(annotation_notification));
    }
    if query.permissions {
        let rows = of.rows(PERMISSION_SELECT).await?;
        found.extend(rows.into_iter().filter_map(permission_notification));
    }
    found.sort_by_key(|found| std::cmp::Reverse((found.created_at, found.id)));
    Ok(found)
}

#[derive(Clone, Copy)]
struct Of<'a> {
    pool: &'a PgPool,
    user: Uuid,
    waits_since: Option<Timestamp>,
}

impl Of<'_> {
    async fn rows<R>(self, select: &str) -> Result<Vec<R>, sqlx::Error>
    where
        R: for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
    {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{select} WHERE notifications.user_id = $1 \
             AND ($3::timestamptz IS NULL OR (notifications.read_at IS NULL \
             AND notifications.emailed_at IS NULL AND notifications.created_at <= $3)) \
             ORDER BY notifications.created_at DESC, notifications.id DESC LIMIT $2"
        )))
        .bind(self.user)
        .bind(self.waits_since.is_none().then_some(INBOX))
        .bind(self.waits_since.map(SqlTimestamp::from))
        .fetch_all(self.pool)
        .await
    }
}

pub async fn mark_read(pool: &PgPool, user: Uuid, ids: &[Uuid]) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE notifications SET read_at = now() \
         WHERE user_id = $1 AND id = ANY($2) AND read_at IS NULL",
    )
    .bind(user)
    .bind(ids)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use presswork_api::{
        Anchor, Comment, Member, NewTask, NewTicket, Patch, Role, TicketChange, TicketState,
    };

    use super::*;
    use crate::accounts::{User, create_user};
    use crate::documents::create_document;
    use crate::links::create_organization;
    use crate::task_comments;
    use crate::testing::test_database;
    use crate::tickets::{add_comment, change_ticket, create_ticket};
    use crate::work::{create_project, create_task, delete_task};

    const ANN: Uuid = Uuid::from_u128(1);
    const BOB: Uuid = Uuid::from_u128(2);
    const CLEO: Uuid = Uuid::from_u128(3);
    const DEV: Uuid = Uuid::from_u128(4);

    fn comment(author: Uuid) -> Comment {
        Comment {
            id: Uuid::now_v7(),
            author_id: Some(author),
            author_name: String::new(),
            text: "Text".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
        }
    }

    fn ticket(authors: &[Uuid], assignee: Option<Uuid>) -> Ticket {
        Ticket {
            id: Uuid::from_u128(9),
            document_id: Uuid::from_u128(10),
            anchor: Anchor {
                start: vec![1],
                end: vec![2],
                quote: "four".to_owned(),
            },
            state: TicketState::Open,
            created_by: authors.first().copied(),
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            comments: authors.iter().copied().map(comment).collect(),
            assignee: assignee.map(|id| Member {
                id,
                name: String::new(),
            }),
            number: 1,
        }
    }

    #[test]
    fn a_new_ticket_tells_only_the_members_that_it_mentions() {
        assert_eq!(
            for_comment(&ticket(&[ANN], None), ANN, &[BOB, ANN]),
            [(BOB, NotificationKind::Mentioned)]
        );
    }

    #[test]
    fn a_chat_reply_tells_a_mentioned_person_one_time() {
        assert_eq!(
            for_chat([ANN, BOB, CLEO], CLEO, &[BOB]),
            [
                (BOB, NotificationKind::ChatMentioned),
                (ANN, NotificationKind::Replied),
            ]
        );
    }

    #[test]
    fn a_reply_tells_the_author_the_assignee_and_the_other_commenters_one_time() {
        let replied = ticket(&[ANN, BOB, ANN, CLEO], Some(DEV));

        assert_eq!(
            for_comment(&replied, CLEO, &[BOB]),
            [
                (BOB, NotificationKind::Mentioned),
                (ANN, NotificationKind::Replied),
                (DEV, NotificationKind::Replied),
            ]
        );
    }

    #[test]
    fn a_new_assignee_is_told_unless_it_assigns_itself_or_did_not_change() {
        let changed = |assignee: Option<Uuid>, previous: Option<Uuid>| Changed {
            ticket: ticket(&[ANN], assignee),
            previous_assignee: previous,
        };

        assert_eq!(for_change(&changed(Some(BOB), None), ANN), Some(BOB));
        assert_eq!(for_change(&changed(Some(BOB), Some(ANN)), ANN), Some(BOB));
        assert_eq!(for_change(&changed(Some(ANN), None), ANN), None);
        assert_eq!(for_change(&changed(Some(BOB), Some(BOB)), ANN), None);
        assert_eq!(for_change(&changed(None, Some(BOB)), ANN), None);
    }

    #[test]
    fn a_long_comment_gives_a_short_excerpt() {
        assert_eq!(excerpt("Which one?"), "Which one?");
        let long = excerpt(&"ß".repeat(300));
        assert_eq!(long.chars().count(), 201);
        assert!(long.ends_with('…'));
    }

    async fn member(pool: &PgPool, organization: Uuid, email: &str, name: &str) -> User {
        let user = create_user(pool, email, name, "correct horse battery")
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, $3)")
            .bind(organization)
            .bind(user.id)
            .bind(Role::Member.as_str())
            .execute(pool)
            .await
            .unwrap();
        user
    }

    async fn ticket_inbox(pool: &PgPool, user: Uuid) -> Vec<Notification> {
        inbox(pool, user, InboxQuery::default()).await.unwrap()
    }

    #[tokio::test]
    async fn the_inbox_keeps_the_notifications_of_a_member_until_they_are_read() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", "Ann").await;
        let bob = member(pool, press.id, "bob@example.com", "Bob").await;
        let notes = create_project(pool, press.id, "Field Notes").await.unwrap();
        let main = create_document(pool, notes.id, ann.id, "chapters/one.typ")
            .await
            .unwrap();
        let created = create_ticket(
            pool,
            main.id,
            ann.id,
            &NewTicket {
                anchor: Anchor {
                    start: vec![1],
                    end: vec![2],
                    quote: "fourtwelve".to_owned(),
                },
                text: "@Bob which number?".to_owned(),
            },
        )
        .await
        .unwrap();
        let assigned = change_ticket(
            pool,
            created.id,
            press.id,
            &TicketChange {
                assignee_id: Patch::Set(bob.id),
                ..TicketChange::default()
            },
        )
        .await
        .unwrap();
        let first = created.comments[0].id;

        let mentioned = notify(
            pool,
            created.id,
            Some(first),
            ann.id,
            &[(bob.id, NotificationKind::Mentioned)],
        )
        .await
        .unwrap();
        let given = notify(
            pool,
            created.id,
            None,
            ann.id,
            &[(bob.id, NotificationKind::Assigned)],
        )
        .await
        .unwrap();
        let answered = add_comment(pool, created.id, bob.id, "Twelve.")
            .await
            .unwrap();
        notify(
            pool,
            created.id,
            answered.comments.last().map(|comment| comment.id),
            bob.id,
            &[(ann.id, NotificationKind::Replied)],
        )
        .await
        .unwrap();

        assert_eq!(assigned.ticket.assignee.unwrap().id, bob.id);
        assert_eq!(mentioned.len(), 1);
        let (user, sent) = &mentioned[0];
        assert_eq!(*user, bob.id);
        assert_eq!(sent.kind, NotificationKind::Mentioned);
        assert_eq!(sent.path, "chapters/one.typ");
        assert_eq!(sent.project_id, notes.id);
        assert_eq!(sent.document_id, main.id);
        assert_eq!(sent.quote, "fourtwelve");
        assert_eq!(sent.actor_name, "Ann");
        assert_eq!(sent.excerpt, "@Bob which number?");
        assert!(!sent.read);
        let inbox_of_bob = ticket_inbox(pool, bob.id).await;
        let kinds: Vec<NotificationKind> = inbox_of_bob
            .iter()
            .map(|notification| notification.kind)
            .collect();
        assert_eq!(
            kinds,
            [NotificationKind::Assigned, NotificationKind::Mentioned]
        );
        assert_eq!(given[0].1.excerpt, "");
        assert_eq!(ticket_inbox(pool, ann.id).await[0].excerpt, "Twelve.");

        mark_read(pool, bob.id, &[sent.id]).await.unwrap();
        mark_read(pool, ann.id, &[given[0].1.id]).await.unwrap();

        let read: Vec<bool> = ticket_inbox(pool, bob.id)
            .await
            .iter()
            .map(|notification| notification.read)
            .collect();
        assert_eq!(read, [false, true]);
    }

    #[tokio::test]
    async fn a_task_notification_tells_the_task_and_goes_away_with_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", "Ann").await;
        let bob = member(pool, press.id, "bob@example.com", "Bob").await;
        let notes = create_project(pool, press.id, "Field Notes").await.unwrap();
        let task = create_task(
            pool,
            notes.id,
            ann.id,
            &NewTask {
                title: "Proof the cover".to_owned(),
                assignee_id: Some(bob.id),
                ..NewTask::default()
            },
        )
        .await
        .unwrap();
        let wanted = InboxQuery {
            tasks: true,
            ..InboxQuery::default()
        };

        let given = [(bob.id, NotificationKind::TaskAssigned)];
        let (told, sent) = notify_task(pool, task.id, None, ann.id, &given)
            .await
            .unwrap()
            .remove(0);

        assert_eq!(told, bob.id);
        assert_eq!(sent.kind, NotificationKind::TaskAssigned);
        assert_eq!(sent.project_id, notes.id);
        assert_eq!(sent.actor_name, "Ann");
        assert_eq!(
            sent.task,
            Some(TaskNotice {
                organization: press.id,
                project_name: "Field Notes".to_owned(),
                task: task.id,
                number: task.number,
                title: "Proof the cover".to_owned(),
            })
        );
        assert_eq!(sent.excerpt, "");
        let comment = task_comments::add(pool, task.id, ann.id, "@Bob which width?")
            .await
            .unwrap();
        let mentioned = [(bob.id, NotificationKind::Mentioned)];
        let (_, asked) = notify_task(pool, task.id, Some(comment.id), ann.id, &mentioned)
            .await
            .unwrap()
            .remove(0);
        assert_eq!(asked.kind, NotificationKind::Mentioned);
        assert_eq!(asked.excerpt, "@Bob which width?");
        assert_eq!(asked.task, sent.task);
        assert_eq!(inbox(pool, bob.id, wanted).await.unwrap(), [asked, sent]);
        assert_eq!(ticket_inbox(pool, bob.id).await, []);
        delete_task(pool, task.id).await.unwrap();
        assert_eq!(inbox(pool, bob.id, wanted).await.unwrap(), []);
    }

    #[tokio::test]
    async fn a_person_that_leaves_the_organization_does_not_see_its_notifications() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", "Ann").await;
        let bob = member(pool, press.id, "bob@example.com", "Bob").await;
        let notes = create_project(pool, press.id, "Field Notes").await.unwrap();
        let main = create_document(pool, notes.id, ann.id, "main.typ")
            .await
            .unwrap();
        let created = create_ticket(
            pool,
            main.id,
            ann.id,
            &NewTicket {
                anchor: Anchor {
                    start: vec![1],
                    end: vec![2],
                    quote: "four".to_owned(),
                },
                text: "Which?".to_owned(),
            },
        )
        .await
        .unwrap();
        notify(
            pool,
            created.id,
            None,
            ann.id,
            &[(bob.id, NotificationKind::Assigned)],
        )
        .await
        .unwrap();

        sqlx::query("DELETE FROM memberships WHERE user_id = $1")
            .bind(bob.id)
            .execute(pool)
            .await
            .unwrap();

        assert_eq!(ticket_inbox(pool, bob.id).await, []);
    }
}
