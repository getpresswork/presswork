use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{NotificationKind, SummaryEmail};
use sqlx::PgPool;
use uuid::Uuid;

use crate::mail::{Mail, Mailer};
use crate::notifications::excerpt;

const CHECK_EVERY: Duration = Duration::from_mins(15);
const GRACE: SignedDuration = SignedDuration::from_hours(1);
const MAX_ITEMS: i64 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) kind: NotificationKind,
    pub(crate) actor: String,
    pub(crate) number: i64,
    pub(crate) project: String,
    pub(crate) path: String,
    pub(crate) quote: String,
    pub(crate) excerpt: String,
    pub(crate) task: bool,
    pub(crate) chat: bool,
}

pub(crate) fn due(setting: SummaryEmail, last: Option<Timestamp>, now: Timestamp) -> bool {
    let hours = match setting {
        SummaryEmail::Off => return false,
        SummaryEmail::Daily => 24,
        SummaryEmail::Weekly => 7 * 24,
    };
    last.is_none_or(|last| now.duration_since(last) >= SignedDuration::from_hours(hours) - GRACE)
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

pub(crate) fn summary_mail(
    to: &str,
    items: &[Item],
    total: usize,
    setting: SummaryEmail,
    public_url: Option<&str>,
) -> Mail {
    let unread = format!("{total} unread notification{}", plural(total));
    let mut body = format!("You have {unread}.\n\n");
    for item in items {
        if item.chat {
            let event = if item.kind == NotificationKind::Replied {
                "wrote a reply"
            } else {
                "wrote your name"
            };
            let _ = writeln!(
                body,
                "- {} {event} in the chat channel #{}.",
                item.actor, item.path
            );
            if !item.excerpt.is_empty() {
                let _ = writeln!(body, "  {}", item.excerpt);
            }
            continue;
        }
        let object = if item.task { "task" } else { "ticket" };
        let number = item.number;
        let event = match item.kind {
            NotificationKind::Assigned | NotificationKind::TaskAssigned => {
                format!("gave {object} #{number} to you")
            }
            NotificationKind::Mentioned | NotificationKind::ChatMentioned => {
                format!("wrote your name in {object} #{number}")
            }
            NotificationKind::Replied if item.task => format!("wrote a comment on task #{number}"),
            NotificationKind::Replied => format!("wrote a reply in ticket #{number}"),
        };
        let place = if item.task {
            item.project.clone()
        } else {
            format!("{}, {}", item.project, item.path)
        };
        let _ = writeln!(
            body,
            "- {} {event}. {place}: \"{}\"",
            item.actor, item.quote
        );
        if !item.excerpt.is_empty() {
            let _ = writeln!(body, "  {}", item.excerpt);
        }
    }
    if total > items.len() {
        let _ = writeln!(body, "... and {} more.", total - items.len());
    }
    let period = match setting {
        SummaryEmail::Weekly => "week",
        SummaryEmail::Off | SummaryEmail::Daily => "day",
    };
    body.push('\n');
    if let Some(url) = public_url {
        let _ = writeln!(body, "Server address: {url}");
    }
    let _ = write!(
        body,
        "Open Presswork to read them. The inbox shows them in full.\n\n\
         You get this summary each {period}. To change this, select Account... in the Presswork menu, and then Email.\n"
    );
    Mail {
        to: to.to_owned(),
        subject: format!("{unread} on Presswork"),
        body,
    }
}

const VISIBLE: &str = "FROM notifications \
     JOIN tickets ON tickets.id = notifications.ticket_id \
     JOIN documents ON documents.id = tickets.document_id \
     JOIN projects ON projects.id = documents.project_id \
     JOIN memberships ON memberships.organization_id = projects.organization_id \
     AND memberships.user_id = notifications.user_id";

const WAITING: &str = "WHERE notifications.user_id = $1 AND notifications.read_at IS NULL \
     AND notifications.emailed_at IS NULL AND notifications.created_at <= $2";

type ItemRow = (String, String, i64, String, String, String, String);

async fn waiting_tasks(
    pool: &PgPool,
    user: Uuid,
    before: Timestamp,
) -> Result<Vec<(Uuid, Item)>, sqlx::Error> {
    let tasks: Vec<(Uuid, String, i64, String, String, String, String)> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT notifications.id, COALESCE(actor.name, ''), tasks.number, projects.name, \
             tasks.title, notifications.kind, COALESCE(task_comments.text, '') \
             FROM notifications \
             JOIN tasks ON tasks.id = notifications.task_id \
             JOIN projects ON projects.id = tasks.project_id \
             JOIN memberships ON memberships.organization_id = projects.organization_id \
             AND memberships.user_id = notifications.user_id \
             LEFT JOIN users actor ON actor.id = notifications.actor_id \
             LEFT JOIN task_comments ON task_comments.id = notifications.task_comment_id \
             {WAITING} ORDER BY notifications.created_at, notifications.id"
        )))
        .bind(user)
        .bind(SqlTimestamp::from(before))
        .fetch_all(pool)
        .await?;
    Ok(tasks
        .into_iter()
        .filter_map(|(id, actor, number, project, title, kind, text)| {
            let item = Item {
                kind: NotificationKind::parse(&kind)?,
                actor,
                number,
                project,
                path: String::new(),
                quote: title,
                excerpt: excerpt(&text),
                task: true,
                chat: false,
            };
            Some((id, item))
        })
        .collect())
}

async fn waiting(
    pool: &PgPool,
    user: Uuid,
    before: Timestamp,
) -> Result<(Vec<Uuid>, Vec<Item>), sqlx::Error> {
    let ids: Vec<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT notifications.id {VISIBLE} {WAITING}"
    )))
    .bind(user)
    .bind(SqlTimestamp::from(before))
    .fetch_all(pool)
    .await?;
    let rows: Vec<ItemRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT notifications.kind, COALESCE(actor.name, ''), tickets.number, projects.name, \
         documents.path, tickets.quote, COALESCE(ticket_comments.text, '') {VISIBLE} \
         LEFT JOIN users actor ON actor.id = notifications.actor_id \
         LEFT JOIN ticket_comments ON ticket_comments.id = notifications.comment_id \
         {WAITING} ORDER BY notifications.created_at, notifications.id LIMIT $3"
    )))
    .bind(user)
    .bind(SqlTimestamp::from(before))
    .bind(MAX_ITEMS)
    .fetch_all(pool)
    .await?;
    let mut items: Vec<Item> = rows
        .into_iter()
        .filter_map(|(kind, actor, number, project, path, quote, text)| {
            Some(Item {
                kind: NotificationKind::parse(&kind)?,
                actor,
                number,
                project,
                path,
                quote,
                excerpt: excerpt(&text),
                task: false,
                chat: false,
            })
        })
        .collect();
    let chat: Vec<(Uuid, String, String, String, String)> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT notifications.id, COALESCE(actor.name, ''), \
         CASE WHEN chat_channels.direct THEN COALESCE(actor.name, '') \
         ELSE chat_channels.name END, chat_messages.text, notifications.kind \
         FROM notifications \
         JOIN chat_messages ON chat_messages.id = notifications.message_id \
         JOIN chat_channels ON chat_channels.id = chat_messages.channel_id \
         JOIN memberships ON memberships.organization_id = chat_channels.organization_id \
         AND memberships.user_id = notifications.user_id \
         LEFT JOIN users actor ON actor.id = notifications.actor_id \
         {WAITING} AND (NOT (chat_channels.direct OR chat_channels.private) OR EXISTS (\
             SELECT 1 FROM chat_channel_members \
             WHERE chat_channel_members.channel_id = chat_channels.id \
             AND chat_channel_members.user_id = notifications.user_id)) \
         ORDER BY notifications.created_at, notifications.id"
        )))
        .bind(user)
        .bind(SqlTimestamp::from(before))
        .fetch_all(pool)
        .await?;
    let mut ids = ids;
    for (id, item) in waiting_tasks(pool, user, before).await? {
        ids.push(id);
        items.push(item);
    }
    for (id, actor, channel, text, kind) in chat {
        let Some(kind) = NotificationKind::parse(&kind) else {
            continue;
        };
        ids.push(id);
        items.push(Item {
            kind,
            actor,
            number: 0,
            project: String::new(),
            path: channel,
            quote: String::new(),
            excerpt: excerpt(&text),
            task: false,
            chat: true,
        });
    }
    items.truncate(usize::try_from(MAX_ITEMS).unwrap_or(usize::MAX));
    Ok((ids, items))
}

pub(crate) async fn send_due(
    pool: &PgPool,
    mailer: &dyn Mailer,
    public_url: Option<&str>,
    now: Timestamp,
) -> Result<usize, sqlx::Error> {
    let before = now - GRACE;
    let users: Vec<(Uuid, String, String, Option<SqlTimestamp>)> = sqlx::query_as(
        "SELECT users.id, users.email, users.summary_email, users.summary_sent_at FROM users \
         WHERE users.summary_email <> 'off' AND EXISTS (SELECT 1 FROM notifications \
         WHERE notifications.user_id = users.id AND notifications.read_at IS NULL \
         AND notifications.emailed_at IS NULL AND notifications.created_at <= $1)",
    )
    .bind(SqlTimestamp::from(before))
    .fetch_all(pool)
    .await?;
    let mut sent = 0;
    for (user, email, setting, last) in users {
        let Some(setting) = SummaryEmail::parse(&setting) else {
            continue;
        };
        if !due(setting, last.map(SqlTimestamp::to_jiff), now) {
            continue;
        }
        let (ids, items) = waiting(pool, user, before).await?;
        if items.is_empty() {
            continue;
        }
        let mail = summary_mail(&email, &items, ids.len(), setting, public_url);
        if let Err(error) = mailer.send(mail).await {
            tracing::warn!(%error, %user, "The summary email was not sent");
            continue;
        }
        let mut transaction = pool.begin().await?;
        sqlx::query("UPDATE notifications SET emailed_at = $2 WHERE id = ANY($1)")
            .bind(&ids)
            .bind(SqlTimestamp::from(now))
            .execute(&mut *transaction)
            .await?;
        sqlx::query("UPDATE users SET summary_sent_at = $2 WHERE id = $1")
            .bind(user)
            .bind(SqlTimestamp::from(now))
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        sent += 1;
    }
    Ok(sent)
}

pub(crate) fn start(pool: PgPool, mailer: Arc<dyn Mailer>, public_url: Option<String>) {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(CHECK_EVERY);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticks.tick().await;
            match send_due(
                &pool,
                mailer.as_ref(),
                public_url.as_deref(),
                Timestamp::now(),
            )
            .await
            {
                Ok(0) => {}
                Ok(sent) => tracing::info!(sent, "Summary emails sent"),
                Err(error) => tracing::warn!(%error, "The summary emails were not sent"),
            }
        }
    });
}
#[cfg(test)]
mod tests {
    use presswork_api::{Anchor, NewTask, NewTicket, Role};

    use super::*;
    use crate::accounts::{User, create_user};
    use crate::documents::create_document;
    use crate::links::create_organization;
    use crate::mail::tests::Outbox;
    use crate::notifications::{mark_read, notify, notify_task};
    use crate::task_comments;
    use crate::testing::test_database;
    use crate::tickets::create_ticket;
    use crate::work::{create_project, create_task};

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn item(kind: NotificationKind, actor: &str, excerpt: &str) -> Item {
        Item {
            kind,
            actor: actor.to_owned(),
            number: 12,
            project: "Field Notes".to_owned(),
            path: "chapters/one.typ".to_owned(),
            quote: "fourtwelve".to_owned(),
            excerpt: excerpt.to_owned(),
            task: false,
            chat: false,
        }
    }

    #[test]
    fn a_summary_is_due_after_its_period_less_one_hour() {
        let now = at("2026-12-03T08:00:00Z");

        assert!(due(SummaryEmail::Daily, None, now));
        assert!(due(
            SummaryEmail::Daily,
            Some(at("2026-12-02T09:00:00Z")),
            now
        ));
        assert!(!due(
            SummaryEmail::Daily,
            Some(at("2026-12-02T09:15:00Z")),
            now
        ));
        assert!(due(
            SummaryEmail::Weekly,
            Some(at("2026-11-26T09:00:00Z")),
            now
        ));
        assert!(!due(
            SummaryEmail::Weekly,
            Some(at("2026-11-27T08:00:00Z")),
            now
        ));
        assert!(!due(SummaryEmail::Off, None, now));
    }

    #[test]
    fn a_summary_lists_each_notification_with_its_ticket_and_file() {
        let items = [
            item(NotificationKind::Assigned, "Ann", ""),
            item(NotificationKind::Mentioned, "Bob", "@Cleo which number?"),
            item(NotificationKind::Replied, "Dev", "Twelve."),
        ];

        let mail = summary_mail(
            "cleo@example.com",
            &items,
            3,
            SummaryEmail::Daily,
            Some("https://press.example.com"),
        );

        assert_eq!(mail.to, "cleo@example.com");
        assert_eq!(mail.subject, "3 unread notifications on Presswork");
        assert!(
            mail.body
                .starts_with("You have 3 unread notifications.\n\n"),
            "{}",
            mail.body
        );
        assert!(
            mail.body.contains(
                "- Ann gave ticket #12 to you. Field Notes, chapters/one.typ: \"fourtwelve\"\n"
            ),
            "{}",
            mail.body
        );
        assert!(
            mail.body.contains(
                "- Bob wrote your name in ticket #12. Field Notes, chapters/one.typ: \"fourtwelve\"\n  @Cleo which number?\n"
            ),
            "{}",
            mail.body
        );
        assert!(
            mail.body
                .contains("- Dev wrote a reply in ticket #12. Field Notes, chapters/one.typ: \"fourtwelve\"\n  Twelve.\n"),
            "{}",
            mail.body
        );
        assert!(
            mail.body
                .contains("Server address: https://press.example.com\n")
        );
        assert!(mail.body.contains("You get this summary each day."));
        assert!(
            mail.body
                .contains("select Account... in the Presswork menu")
        );
    }

    #[test]
    fn a_chat_mention_and_a_chat_reply_tell_the_channel_and_the_message() {
        let mention = Item {
            kind: NotificationKind::ChatMentioned,
            actor: "Ann".to_owned(),
            number: 0,
            project: String::new(),
            path: "production".to_owned(),
            quote: String::new(),
            excerpt: "@Bob the proofs are ready.".to_owned(),
            task: false,
            chat: true,
        };
        let reply = Item {
            kind: NotificationKind::Replied,
            excerpt: "The cream one.".to_owned(),
            ..mention.clone()
        };
        let items = [mention, reply];

        let mail = summary_mail("bob@example.com", &items, 2, SummaryEmail::Daily, None);

        assert!(
            mail.body
                .contains("- Ann wrote your name in the chat channel #production.\n  @Bob the proofs are ready.\n- Ann wrote a reply in the chat channel #production.\n  The cream one.\n"),
            "{}",
            mail.body
        );
    }

    #[test]
    fn a_task_tells_its_number_its_project_its_title_and_the_comment() {
        let on_cover = |kind: NotificationKind, excerpt: &str| Item {
            kind,
            actor: "Ann".to_owned(),
            number: 14,
            project: "Field Notes".to_owned(),
            path: String::new(),
            quote: "Proof the cover".to_owned(),
            excerpt: excerpt.to_owned(),
            task: true,
            chat: false,
        };
        let items = [
            on_cover(NotificationKind::TaskAssigned, ""),
            on_cover(NotificationKind::Mentioned, "@Bob which width?"),
            on_cover(NotificationKind::Replied, "Nine."),
        ];

        let mail = summary_mail("bob@example.com", &items, 3, SummaryEmail::Daily, None);

        for line in [
            "- Ann gave task #14 to you. Field Notes: \"Proof the cover\"\n",
            "- Ann wrote your name in task #14. Field Notes: \"Proof the cover\"\n  @Bob which width?\n",
            "- Ann wrote a comment on task #14. Field Notes: \"Proof the cover\"\n  Nine.\n",
        ] {
            assert!(mail.body.contains(line), "{line} is not in {}", mail.body);
        }
    }

    #[tokio::test]
    async fn a_summary_has_the_tasks_that_wait_in_the_inbox() {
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
        let given = [(bob.id, NotificationKind::TaskAssigned)];
        notify_task(pool, task.id, None, ann.id, &given)
            .await
            .unwrap();
        let comment = task_comments::add(pool, task.id, ann.id, "The spine is new.")
            .await
            .unwrap();
        let replied = [(bob.id, NotificationKind::Replied)];
        notify_task(pool, task.id, Some(comment.id), ann.id, &replied)
            .await
            .unwrap();
        let outbox = Outbox::default();

        let later = Timestamp::now() + SignedDuration::from_hours(2);
        let sent = send_due(pool, &outbox, None, later).await.unwrap();

        assert_eq!(sent, 1);
        let mails = outbox.mails();
        for line in [
            "- Ann gave task #1 to you. Field Notes: \"Proof the cover\"\n",
            "- Ann wrote a comment on task #1. Field Notes: \"Proof the cover\"\n  The spine is new.\n",
        ] {
            assert!(mails[0].body.contains(line), "{}", mails[0].body);
        }
    }

    #[test]
    fn a_long_summary_tells_how_many_more_there_are() {
        let items = [item(NotificationKind::Assigned, "Ann", "")];

        let one = summary_mail("cleo@example.com", &items, 1, SummaryEmail::Weekly, None);
        let more = summary_mail("cleo@example.com", &items, 61, SummaryEmail::Weekly, None);

        assert_eq!(one.subject, "1 unread notification on Presswork");
        assert!(one.body.starts_with("You have 1 unread notification.\n\n"));
        assert!(one.body.contains("You get this summary each week."));
        assert!(!one.body.contains("Server address"));
        assert!(more.body.contains("\n... and 60 more.\n"), "{}", more.body);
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

    #[tokio::test]
    async fn the_worker_sends_one_summary_of_the_old_unread_notifications() {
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
        let ticket = create_ticket(
            pool,
            main.id,
            ann.id,
            &NewTicket {
                anchor: Anchor {
                    start: vec![1],
                    end: vec![2],
                    quote: "four".to_owned(),
                },
                text: "@Bob which number?".to_owned(),
            },
        )
        .await
        .unwrap();
        let comment = Some(ticket.comments[0].id);
        let mut made = Vec::new();
        for (user, kind) in [
            (bob.id, NotificationKind::Mentioned),
            (bob.id, NotificationKind::Assigned),
            (bob.id, NotificationKind::Replied),
            (ann.id, NotificationKind::Replied),
        ] {
            let sent = notify(pool, ticket.id, comment, ann.id, &[(user, kind)])
                .await
                .unwrap();
            made.push(sent[0].1.id);
        }
        sqlx::query(
            "UPDATE notifications SET created_at = now() - interval '2 hours' WHERE id <> $1",
        )
        .bind(made[1])
        .execute(pool)
        .await
        .unwrap();
        mark_read(pool, bob.id, &[made[2]]).await.unwrap();
        sqlx::query("UPDATE users SET summary_email = 'off' WHERE id = $1")
            .bind(ann.id)
            .execute(pool)
            .await
            .unwrap();
        let outbox = Outbox::default();
        let now = Timestamp::now();

        let first = send_due(pool, &outbox, None, now).await.unwrap();
        let again = send_due(pool, &outbox, None, now + SignedDuration::from_hours(2))
            .await
            .unwrap();
        let next_day = send_due(pool, &outbox, None, now + SignedDuration::from_hours(25))
            .await
            .unwrap();

        assert_eq!((first, again, next_day), (1, 0, 1));
        let mails = outbox.mails();
        assert_eq!(mails[0].to, "bob@example.com");
        assert_eq!(mails[0].subject, "1 unread notification on Presswork");
        assert!(
            mails[0]
                .body
                .contains("- Ann wrote your name in ticket #1. Field Notes, main.typ: \"four\"\n  @Bob which number?\n"),
            "{}",
            mails[0].body
        );
        assert!(
            mails[1].body.contains("gave ticket #1 to you"),
            "{}",
            mails[1].body
        );
        assert!(
            !mails[1].body.contains("wrote your name"),
            "{}",
            mails[1].body
        );
    }
}
