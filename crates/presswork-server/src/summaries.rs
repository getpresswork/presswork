use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{Notification, NotificationKind, Permission, PermissionAnswer, SummaryEmail};
use sqlx::PgPool;
use uuid::Uuid;

use crate::mail::{Mail, Mailer};
use crate::notifications;

const CHECK_EVERY: Duration = Duration::from_mins(15);
const GRACE: SignedDuration = SignedDuration::from_hours(1);
const MAX_ITEMS: usize = 50;

/// One line of the email, with the text below it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    line: String,
    text: String,
}

/// What the notification of a ticket does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TicketPlace {
    number: i64,
    project: String,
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

fn summary_mail(
    to: &str,
    items: &[Item],
    total: usize,
    setting: SummaryEmail,
    public_url: Option<&str>,
) -> Mail {
    let unread = format!("{total} unread notification{}", plural(total));
    let mut body = format!("You have {unread}.\n\n");
    for item in items {
        let _ = writeln!(body, "- {}", item.line);
        if !item.text.is_empty() {
            let _ = writeln!(body, "  {}", item.text);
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

fn item(notification: Notification, tickets: &HashMap<Uuid, TicketPlace>) -> Option<Item> {
    let kind = notification.kind;
    let has_name = matches!(
        kind,
        NotificationKind::Mentioned | NotificationKind::ChatMentioned
    );
    let is_given = matches!(
        kind,
        NotificationKind::Assigned | NotificationKind::TaskAssigned
    );
    let words = if let Some(chat) = &notification.chat {
        let event = if has_name {
            "wrote your name"
        } else {
            "wrote a reply"
        };
        format!("{event} in the chat channel #{}.", chat.channel_name)
    } else if let Some(task) = &notification.task {
        let number = task.number;
        let event = if is_given {
            format!("gave task #{number} to you")
        } else if has_name {
            format!("wrote your name in task #{number}")
        } else {
            format!("wrote a comment on task #{number}")
        };
        format!("{event}. {}: \"{}\"", task.project_name, task.title)
    } else if let Some(proof) = &notification.proof {
        format!(
            "wrote a comment on a proof. {}: \"{}\", page {}",
            proof.project_name, proof.title, proof.page
        )
    } else if let Some(note) = &notification.annotation {
        let event = if has_name {
            "wrote your name in"
        } else {
            "wrote a reply to"
        };
        format!(
            "{event} a note in the library. \"{}\", page {}",
            note.title, note.page
        )
    } else if let Some(notice) = &notification.permission {
        let function = match notice.permission {
            Permission::SeePrice => "see the price of one copy",
            Permission::UseClaude => "use Claude",
            Permission::EditText
            | Permission::UseLibrary
            | Permission::UseChat
            | Permission::SeeAllProjects
            | Permission::Unknown => return None,
        };
        let words = match (kind, notice.answer) {
            (NotificationKind::PermissionRequested, None) => format!("wants to {function}"),
            (NotificationKind::PermissionRequested, Some(_)) | (_, None) => return None,
            (_, Some(PermissionAnswer::Day)) => format!("lets you {function} for a day"),
            (_, Some(PermissionAnswer::Week)) => format!("lets you {function} for a week"),
            (_, Some(PermissionAnswer::Refused)) => format!("does not let you {function}"),
        };
        format!("{words}. {}", notice.project_name)
    } else {
        let TicketPlace { number, project } = tickets.get(&notification.ticket_id)?;
        let event = if is_given {
            format!("gave ticket #{number} to you")
        } else if has_name {
            format!("wrote your name in ticket #{number}")
        } else {
            format!("wrote a reply in ticket #{number}")
        };
        format!(
            "{event}. {project}, {}: \"{}\"",
            notification.path, notification.quote
        )
    };
    Some(Item {
        line: format!("{} {words}", notification.actor_name),
        text: notification.excerpt,
    })
}

async fn places(
    pool: &PgPool,
    notifications: &[Notification],
) -> Result<HashMap<Uuid, TicketPlace>, sqlx::Error> {
    let tickets: Vec<Uuid> = notifications
        .iter()
        .map(|notification| notification.ticket_id)
        .collect();
    let rows: Vec<(Uuid, i64, String)> = sqlx::query_as(
        "SELECT tickets.id, tickets.number, projects.name FROM tickets \
         JOIN documents ON documents.id = tickets.document_id \
         JOIN projects ON projects.id = documents.project_id WHERE tickets.id = ANY($1)",
    )
    .bind(tickets)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(ticket, number, project)| (ticket, TicketPlace { number, project }))
        .collect())
}

/// The IDs of all notifications that wait, and the lines for the first ones.
async fn waiting(
    pool: &PgPool,
    user: Uuid,
    before: Timestamp,
) -> Result<(Vec<Uuid>, Vec<Item>), sqlx::Error> {
    let mut found = notifications::waiting(pool, user, before).await?;
    let ids = found.iter().map(|notification| notification.id).collect();
    found.truncate(MAX_ITEMS);
    let tickets = places(pool, &found).await?;
    let items = found
        .into_iter()
        .filter_map(|notification| item(notification, &tickets))
        .collect();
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
    use presswork_api::{
        Anchor, AnnotationNotice, ChatNotice, NewTask, NewTicket, PermissionNotice, ProofNotice,
        Role, TaskNotice,
    };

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

    const QUERY: Uuid = Uuid::from_u128(12);

    fn notice(kind: NotificationKind, actor: &str, excerpt: &str) -> Notification {
        Notification {
            id: Uuid::nil(),
            kind,
            ticket_id: QUERY,
            document_id: Uuid::nil(),
            project_id: Uuid::nil(),
            path: "chapters/one.typ".to_owned(),
            quote: "fourtwelve".to_owned(),
            actor_id: None,
            actor_name: actor.to_owned(),
            excerpt: excerpt.to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
            read: false,
            chat: None,
            task: None,
            proof: None,
            annotation: None,
            permission: None,
        }
    }

    fn lines(notifications: impl IntoIterator<Item = Notification>) -> Vec<Item> {
        let place = TicketPlace {
            number: 12,
            project: "Field Notes".to_owned(),
        };
        let tickets = HashMap::from([(QUERY, place)]);
        notifications
            .into_iter()
            .map(|notification| item(notification, &tickets).unwrap())
            .collect()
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
        let items = lines([
            notice(NotificationKind::Assigned, "Ann", ""),
            notice(NotificationKind::Mentioned, "Bob", "@Cleo which number?"),
            notice(NotificationKind::Replied, "Dev", "Twelve."),
        ]);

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
        let in_production = |kind: NotificationKind, words: &str| Notification {
            chat: Some(ChatNotice {
                organization: Uuid::nil(),
                channel: Uuid::nil(),
                channel_name: "production".to_owned(),
                message: Uuid::nil(),
                thread: None,
            }),
            ..notice(kind, "Ann", words)
        };
        let items = lines([
            in_production(
                NotificationKind::ChatMentioned,
                "@Bob the proofs are ready.",
            ),
            in_production(NotificationKind::Replied, "The cream one."),
        ]);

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
        let on_cover = |kind: NotificationKind, words: &str| Notification {
            task: Some(TaskNotice {
                organization: Uuid::nil(),
                project_name: "Field Notes".to_owned(),
                task: Uuid::nil(),
                number: 14,
                title: "Proof the cover".to_owned(),
            }),
            ..notice(kind, "Ann", words)
        };
        let items = lines([
            on_cover(NotificationKind::TaskAssigned, ""),
            on_cover(NotificationKind::Mentioned, "@Bob which width?"),
            on_cover(NotificationKind::Replied, "Nine."),
        ]);

        let mail = summary_mail("bob@example.com", &items, 3, SummaryEmail::Daily, None);

        for line in [
            "- Ann gave task #14 to you. Field Notes: \"Proof the cover\"\n",
            "- Ann wrote your name in task #14. Field Notes: \"Proof the cover\"\n  @Bob which width?\n",
            "- Ann wrote a comment on task #14. Field Notes: \"Proof the cover\"\n  Nine.\n",
        ] {
            assert!(mail.body.contains(line), "{line} is not in {}", mail.body);
        }
    }

    #[test]
    fn a_comment_on_a_proof_and_a_reply_to_a_note_tell_their_page() {
        let on_proof = Notification {
            proof: Some(ProofNotice {
                project_name: "Field Notes".to_owned(),
                proof: Uuid::nil(),
                title: "First proofs".to_owned(),
                page: 3,
            }),
            ..notice(NotificationKind::Replied, "Cleo", "The line is too long.")
        };
        let on_note = |kind: NotificationKind| Notification {
            annotation: Some(AnnotationNotice {
                organization: Uuid::nil(),
                work: Uuid::nil(),
                edition: Uuid::nil(),
                annotation: Uuid::nil(),
                title: "Atlas of Presses".to_owned(),
                page: 87,
            }),
            ..notice(kind, "Dev", "The same grain.")
        };

        let lines: Vec<String> = lines([
            on_proof,
            on_note(NotificationKind::Replied),
            on_note(NotificationKind::Mentioned),
        ])
        .into_iter()
        .map(|item| item.line)
        .collect();

        assert_eq!(
            lines,
            [
                "Cleo wrote a comment on a proof. Field Notes: \"First proofs\", page 3",
                "Dev wrote a reply to a note in the library. \"Atlas of Presses\", page 87",
                "Dev wrote your name in a note in the library. \"Atlas of Presses\", page 87",
            ]
        );
    }

    #[test]
    fn a_request_for_a_permission_and_its_answer_name_the_function() {
        let about = |kind, answer| {
            let notification = Notification {
                permission: Some(PermissionNotice {
                    organization: Uuid::nil(),
                    project_name: "Field Notes".to_owned(),
                    request: Uuid::nil(),
                    permission: Permission::SeePrice,
                    answer,
                }),
                ..notice(kind, "Bob", "")
            };
            item(notification, &HashMap::new()).map(|item| item.line)
        };
        let requested = NotificationKind::PermissionRequested;
        let answered = NotificationKind::PermissionAnswered;

        assert_eq!(
            about(requested, None).as_deref(),
            Some("Bob wants to see the price of one copy. Field Notes")
        );
        assert_eq!(about(requested, Some(PermissionAnswer::Day)), None);
        assert_eq!(
            about(answered, Some(PermissionAnswer::Week)).as_deref(),
            Some("Bob lets you see the price of one copy for a week. Field Notes")
        );
        assert_eq!(
            about(answered, Some(PermissionAnswer::Refused)).as_deref(),
            Some("Bob does not let you see the price of one copy. Field Notes")
        );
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
        let items = lines([notice(NotificationKind::Assigned, "Ann", "")]);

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
