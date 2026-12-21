use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::live::{ChatFile, ChatMessage};
use presswork_api::{Channel, Member};
use sqlx::PgPool;
use uuid::Uuid;

pub(crate) const RECENT: i64 = 100;
const MAX_REPLIES: i64 = 500;
const MAX_TEXT_CHARACTERS: usize = 4000;
const MAX_NAME_CHARACTERS: usize = 80;
const GENERAL: &str = "general";
const UNIQUE_VIOLATION: &str = "23505";
const MAX_OTHERS: usize = 8;
const DIRECT: &str = "direct";

#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("a message must have 1 to 4000 characters")]
    InvalidText,
    #[error("a channel name must have 1 to 80 characters and no line breaks")]
    InvalidName,
    #[error("the organization has a channel with this name")]
    NameTaken,
    #[error("a direct conversation needs 1 to 8 other members of the organization")]
    InvalidMembers,
    #[error("a reply must answer a message of its channel that is not a reply")]
    InvalidReply,
    #[error("each person must be a member of the organization")]
    NotMembers,
    #[error("only a private channel can get members")]
    NotPrivate,
    #[error("the last member cannot leave a private channel")]
    LastMember,
    #[error("the item does not exist")]
    NotFound,
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

type MessageRow = (
    Uuid,
    Uuid,
    Uuid,
    Option<Uuid>,
    String,
    String,
    SqlTimestamp,
    Option<Uuid>,
    i64,
    Option<Uuid>,
    Option<String>,
    Option<String>,
    Option<i64>,
);

const MESSAGE_COLUMNS: &str = "chat_messages.id, chat_messages.organization_id, \
     chat_messages.channel_id, chat_messages.author_id, COALESCE(users.name, '') AS name, \
     chat_messages.text, chat_messages.sent_at, chat_messages.reply_to, \
     (SELECT count(*) FROM chat_messages AS answers \
      WHERE answers.reply_to = chat_messages.id) AS replies, \
     chat_messages.file_id, chat_messages.file_name, chat_messages.file_type, \
     chat_messages.file_size";
type ChannelRow = (Uuid, Uuid, String, bool, SqlTimestamp, bool, bool);

fn message(
    (
        id,
        organization,
        channel,
        author,
        author_name,
        text,
        sent_at,
        reply_to,
        replies,
        file_id,
        file_name,
        file_type,
        file_size,
    ): MessageRow,
) -> ChatMessage {
    let file = match (file_id, file_name, file_type, file_size) {
        (Some(file_id), Some(name), Some(media_type), Some(size)) => Some(ChatFile {
            id: file_id,
            name,
            media_type,
            size: u64::try_from(size).unwrap_or_default(),
        }),
        _ => None,
    };
    ChatMessage {
        id,
        organization,
        author: author.unwrap_or_default(),
        author_name,
        text,
        sent_at: sent_at.to_jiff(),
        channel,
        reply_to,
        replies: u32::try_from(replies).unwrap_or(u32::MAX),
        file,
    }
}

fn channel((id, organization_id, name, general, created, direct, private): ChannelRow) -> Channel {
    Channel {
        id,
        organization_id,
        name,
        general,
        created_at: created.to_jiff(),
        direct,
        private,
        members: Vec::new(),
    }
}

pub(crate) fn parse_text(text: &str) -> Result<&str, ChatError> {
    let text = text.trim();
    if (1..=MAX_TEXT_CHARACTERS).contains(&text.chars().count()) {
        Ok(text)
    } else {
        Err(ChatError::InvalidText)
    }
}

pub(crate) fn parse_name(name: &str) -> Result<&str, ChatError> {
    let name = name.trim().trim_start_matches('#').trim();
    if (1..=MAX_NAME_CHARACTERS).contains(&name.chars().count()) && !name.contains(char::is_control)
    {
        Ok(name)
    } else {
        Err(ChatError::InvalidName)
    }
}

pub async fn general_channel(pool: &PgPool, organization_id: Uuid) -> Result<Uuid, ChatError> {
    sqlx::query(
        "INSERT INTO chat_channels (id, organization_id, name, general) \
         VALUES ($1, $2, $3, true) ON CONFLICT DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(organization_id)
    .bind(GENERAL)
    .execute(pool)
    .await?;
    sqlx::query_scalar("SELECT id FROM chat_channels WHERE organization_id = $1 AND general")
        .bind(organization_id)
        .fetch_optional(pool)
        .await?
        .ok_or(ChatError::NotFound)
}

pub async fn channels(
    pool: &PgPool,
    organization_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<Channel>, ChatError> {
    general_channel(pool, organization_id).await?;
    let rows: Vec<ChannelRow> = sqlx::query_as(
        "SELECT chat_channels.id, chat_channels.organization_id, \
         CASE WHEN chat_channels.direct THEN COALESCE((\
             SELECT string_agg(users.name, ', ' ORDER BY users.name) \
             FROM chat_channel_members JOIN users ON users.id = chat_channel_members.user_id \
             WHERE chat_channel_members.channel_id = chat_channels.id \
             AND chat_channel_members.user_id <> $2), '') \
         ELSE chat_channels.name END AS shown, \
         chat_channels.general, chat_channels.created_at, chat_channels.direct, \
         chat_channels.private \
         FROM chat_channels WHERE chat_channels.organization_id = $1 \
         AND (NOT (chat_channels.direct OR chat_channels.private) OR EXISTS (SELECT 1 FROM chat_channel_members \
              WHERE chat_channel_members.channel_id = chat_channels.id \
              AND chat_channel_members.user_id = $2)) \
         ORDER BY chat_channels.direct, chat_channels.general DESC, lower(name), \
         chat_channels.id",
    )
    .bind(organization_id)
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    let mut found: Vec<Channel> = rows.into_iter().map(channel).collect();
    let closed: Vec<Uuid> = found
        .iter()
        .filter(|channel| channel.direct || channel.private)
        .map(|channel| channel.id)
        .collect();
    if !closed.is_empty() {
        let members: Vec<(Uuid, Uuid, String)> = sqlx::query_as(
            "SELECT chat_channel_members.channel_id, users.id, users.name \
             FROM chat_channel_members JOIN users ON users.id = chat_channel_members.user_id \
             WHERE chat_channel_members.channel_id = ANY($1) ORDER BY users.name, users.id",
        )
        .bind(&closed)
        .fetch_all(pool)
        .await?;
        for (channel_id, id, name) in members {
            if let Some(channel) = found.iter_mut().find(|channel| channel.id == channel_id) {
                channel.members.push(Member { id, name });
            }
        }
    }
    Ok(found)
}

pub async fn channel_for(
    pool: &PgPool,
    channel_id: Uuid,
    user_id: Uuid,
) -> Result<Option<Channel>, ChatError> {
    let Some(organization) = channel_organization(pool, channel_id).await? else {
        return Ok(None);
    };
    Ok(channels(pool, organization, user_id)
        .await?
        .into_iter()
        .find(|channel| channel.id == channel_id))
}

pub async fn may_use(pool: &PgPool, channel_id: Uuid, user_id: Uuid) -> Result<bool, ChatError> {
    let allowed: Option<bool> = sqlx::query_scalar(
        "SELECT NOT (direct OR private) OR EXISTS (SELECT 1 FROM chat_channel_members \
         WHERE channel_id = $1 AND user_id = $2) FROM chat_channels WHERE id = $1",
    )
    .bind(channel_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(allowed.unwrap_or(false))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Direct {
    pub channel: Channel,
    pub created: bool,
    pub members: Vec<Uuid>,
}

pub async fn direct_channel(
    pool: &PgPool,
    organization_id: Uuid,
    user_id: Uuid,
    others: &[Uuid],
) -> Result<Direct, ChatError> {
    let mut members: Vec<Uuid> = others.iter().copied().chain([user_id]).collect();
    members.sort_unstable();
    members.dedup();
    if !(2..=MAX_OTHERS + 1).contains(&members.len()) {
        return Err(ChatError::InvalidMembers);
    }
    let known: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM memberships WHERE organization_id = $1 AND user_id = ANY($2)",
    )
    .bind(organization_id)
    .bind(&members)
    .fetch_one(pool)
    .await?;
    if usize::try_from(known).ok() != Some(members.len()) {
        return Err(ChatError::InvalidMembers);
    }
    let key = members
        .iter()
        .map(Uuid::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let mut transaction = pool.begin().await?;
    let inserted: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO chat_channels (id, organization_id, name, direct, members_key, created_by) \
         VALUES ($1, $2, $3, true, $4, $5) ON CONFLICT DO NOTHING RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(organization_id)
    .bind(DIRECT)
    .bind(&key)
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await?;
    let id = match inserted {
        Some(id) => {
            for member in &members {
                sqlx::query(
                    "INSERT INTO chat_channel_members (channel_id, user_id) VALUES ($1, $2)",
                )
                .bind(id)
                .bind(member)
                .execute(&mut *transaction)
                .await?;
            }
            id
        }
        None => {
            sqlx::query_scalar(
                "SELECT id FROM chat_channels WHERE organization_id = $1 AND direct \
             AND members_key = $2",
            )
            .bind(organization_id)
            .bind(&key)
            .fetch_one(&mut *transaction)
            .await?
        }
    };
    transaction.commit().await?;
    let channel = channel_for(pool, id, user_id)
        .await?
        .ok_or(ChatError::NotFound)?;
    Ok(Direct {
        channel,
        created: inserted.is_some(),
        members,
    })
}

pub async fn create_channel(
    pool: &PgPool,
    organization_id: Uuid,
    author_id: Uuid,
    name: &str,
    private: bool,
) -> Result<Channel, ChatError> {
    let name = parse_name(name)?;
    general_channel(pool, organization_id).await?;
    let mut transaction = pool.begin().await?;
    let row: Result<ChannelRow, sqlx::Error> = sqlx::query_as(
        "INSERT INTO chat_channels (id, organization_id, name, created_by, private) \
         VALUES ($1, $2, $3, $4, $5) \
         RETURNING id, organization_id, name, general, created_at, direct, private",
    )
    .bind(Uuid::now_v7())
    .bind(organization_id)
    .bind(name)
    .bind(author_id)
    .bind(private)
    .fetch_one(&mut *transaction)
    .await;
    let made = match row {
        Ok(row) => channel(row),
        Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some(UNIQUE_VIOLATION) => {
            return Err(ChatError::NameTaken);
        }
        Err(error) => return Err(error.into()),
    };
    if private {
        sqlx::query("INSERT INTO chat_channel_members (channel_id, user_id) VALUES ($1, $2)")
            .bind(made.id)
            .bind(author_id)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    if private {
        return channel_for(pool, made.id, author_id)
            .await?
            .ok_or(ChatError::NotFound);
    }
    Ok(made)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grown {
    pub channel: Channel,
    pub added: Vec<Uuid>,
}

pub async fn add_members(
    pool: &PgPool,
    channel_id: Uuid,
    user_id: Uuid,
    members: &[Uuid],
) -> Result<Grown, ChatError> {
    let Some(shown) = channel_for(pool, channel_id, user_id).await? else {
        return Err(ChatError::NotFound);
    };
    if !shown.private {
        return Err(ChatError::NotPrivate);
    }
    let mut members = members.to_vec();
    members.sort_unstable();
    members.dedup();
    let known: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM memberships WHERE organization_id = $1 AND user_id = ANY($2)",
    )
    .bind(shown.organization_id)
    .bind(&members)
    .fetch_one(pool)
    .await?;
    if usize::try_from(known).ok() != Some(members.len()) {
        return Err(ChatError::NotMembers);
    }
    let added: Vec<Uuid> = sqlx::query_scalar(
        "INSERT INTO chat_channel_members (channel_id, user_id) \
         SELECT $1, unnest($2::uuid[]) ON CONFLICT DO NOTHING RETURNING user_id",
    )
    .bind(channel_id)
    .bind(&members)
    .fetch_all(pool)
    .await?;
    let channel = channel_for(pool, channel_id, user_id)
        .await?
        .ok_or(ChatError::NotFound)?;
    Ok(Grown { channel, added })
}

pub async fn remove_member(
    pool: &PgPool,
    channel_id: Uuid,
    user_id: Uuid,
    member: Uuid,
) -> Result<Uuid, ChatError> {
    let Some(shown) = channel_for(pool, channel_id, user_id).await? else {
        return Err(ChatError::NotFound);
    };
    if !shown.private {
        return Err(ChatError::NotPrivate);
    }
    if !shown.members.iter().any(|known| known.id == member) {
        return Err(ChatError::NotFound);
    }
    if shown.members.len() == 1 {
        return Err(ChatError::LastMember);
    }
    sqlx::query("DELETE FROM chat_channel_members WHERE channel_id = $1 AND user_id = $2")
        .bind(channel_id)
        .bind(member)
        .execute(pool)
        .await?;
    Ok(shown.organization_id)
}

pub async fn thread_people(pool: &PgPool, message_id: Uuid) -> Result<Vec<Uuid>, ChatError> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT author_id FROM chat_messages \
         WHERE (id = $1 OR reply_to = $1) AND author_id IS NOT NULL",
    )
    .bind(message_id)
    .fetch_all(pool)
    .await?)
}

pub async fn readers(pool: &PgPool, channel_id: Uuid) -> Result<Vec<Member>, ChatError> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT users.id, users.name FROM chat_channels \
         JOIN memberships ON memberships.organization_id = chat_channels.organization_id \
         JOIN users ON users.id = memberships.user_id \
         WHERE chat_channels.id = $1 AND (NOT (chat_channels.direct OR chat_channels.private) \
         OR EXISTS (SELECT 1 FROM chat_channel_members \
              WHERE chat_channel_members.channel_id = chat_channels.id \
              AND chat_channel_members.user_id = users.id)) \
         ORDER BY users.name, users.id",
    )
    .bind(channel_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name)| Member { id, name })
        .collect())
}

pub async fn channel_organization(
    pool: &PgPool,
    channel_id: Uuid,
) -> Result<Option<Uuid>, ChatError> {
    Ok(
        sqlx::query_scalar("SELECT organization_id FROM chat_channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn post(
    pool: &PgPool,
    channel_id: Uuid,
    author_id: Uuid,
    text: &str,
    reply_to: Option<Uuid>,
) -> Result<ChatMessage, ChatError> {
    insert(
        pool,
        channel_id,
        author_id,
        parse_text(text)?,
        reply_to,
        None,
    )
    .await
}

pub async fn post_file(
    pool: &PgPool,
    channel_id: Uuid,
    author_id: Uuid,
    file: &ChatFile,
    reply_to: Option<Uuid>,
) -> Result<ChatMessage, ChatError> {
    insert(
        pool,
        channel_id,
        author_id,
        &file.name,
        reply_to,
        Some(file),
    )
    .await
}

pub async fn file(
    pool: &PgPool,
    file_id: Uuid,
) -> Result<Option<(Uuid, Uuid, ChatFile)>, ChatError> {
    let found: Option<(Uuid, Uuid, String, String, i64)> = sqlx::query_as(
        "SELECT organization_id, channel_id, file_name, file_type, file_size \
         FROM chat_messages WHERE file_id = $1",
    )
    .bind(file_id)
    .fetch_optional(pool)
    .await?;
    Ok(
        found.map(|(organization, channel, name, media_type, size)| {
            (
                organization,
                channel,
                ChatFile {
                    id: file_id,
                    name,
                    media_type,
                    size: u64::try_from(size).unwrap_or_default(),
                },
            )
        }),
    )
}

async fn insert(
    pool: &PgPool,
    channel_id: Uuid,
    author_id: Uuid,
    text: &str,
    reply_to: Option<Uuid>,
    file: Option<&ChatFile>,
) -> Result<ChatMessage, ChatError> {
    if let Some(parent) = reply_to {
        let found: Option<(Uuid, Option<Uuid>)> =
            sqlx::query_as("SELECT channel_id, reply_to FROM chat_messages WHERE id = $1")
                .bind(parent)
                .fetch_optional(pool)
                .await?;
        if found != Some((channel_id, None)) {
            return Err(ChatError::InvalidReply);
        }
    }
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO chat_messages (id, organization_id, channel_id, author_id, text, reply_to, \
         file_id, file_name, file_type, file_size) \
         SELECT $1, organization_id, id, $3, $4, $5, $6, $7, $8, $9 FROM chat_channels \
         WHERE id = $2 RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(channel_id)
    .bind(author_id)
    .bind(text)
    .bind(reply_to)
    .bind(file.map(|file| file.id))
    .bind(file.map(|file| file.name.as_str()))
    .bind(file.map(|file| file.media_type.as_str()))
    .bind(file.map(|file| i64::try_from(file.size).unwrap_or(i64::MAX)))
    .fetch_optional(pool)
    .await?;
    let id = id.ok_or(ChatError::NotFound)?;
    let row: MessageRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {MESSAGE_COLUMNS} FROM chat_messages \
         LEFT JOIN users ON users.id = chat_messages.author_id WHERE chat_messages.id = $1"
    )))
    .bind(id)
    .fetch_one(pool)
    .await?;
    Ok(message(row))
}

pub async fn recent(
    pool: &PgPool,
    channel_id: Uuid,
    limit: i64,
) -> Result<Vec<ChatMessage>, ChatError> {
    let rows: Vec<MessageRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT * FROM (SELECT {MESSAGE_COLUMNS} FROM chat_messages \
             LEFT JOIN users ON users.id = chat_messages.author_id \
             WHERE chat_messages.channel_id = $1 AND chat_messages.reply_to IS NULL \
             ORDER BY chat_messages.sent_at DESC, chat_messages.id DESC LIMIT $2) AS recent \
         ORDER BY sent_at, id"
    )))
    .bind(channel_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(message).collect())
}

pub async fn unread(pool: &PgPool, channel_id: Uuid, user_id: Uuid) -> Result<u32, ChatError> {
    sqlx::query(
        "INSERT INTO chat_reads (channel_id, user_id, read_at) VALUES ($1, $2, now()) \
         ON CONFLICT DO NOTHING",
    )
    .bind(channel_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM chat_messages JOIN chat_reads \
         ON chat_reads.channel_id = chat_messages.channel_id AND chat_reads.user_id = $2 \
         WHERE chat_messages.channel_id = $1 AND chat_messages.sent_at > chat_reads.read_at \
         AND chat_messages.author_id IS DISTINCT FROM $2",
    )
    .bind(channel_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(u32::try_from(count).unwrap_or(u32::MAX))
}

pub async fn mark_read(pool: &PgPool, channel_id: Uuid, user_id: Uuid) -> Result<(), ChatError> {
    sqlx::query(
        "INSERT INTO chat_reads (channel_id, user_id, read_at) VALUES ($1, $2, now()) \
         ON CONFLICT (channel_id, user_id) DO UPDATE SET read_at = EXCLUDED.read_at",
    )
    .bind(channel_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn replies(
    pool: &PgPool,
    message_id: Uuid,
) -> Result<Option<(Uuid, Vec<ChatMessage>)>, ChatError> {
    let channel: Option<Uuid> = sqlx::query_scalar(
        "SELECT channel_id FROM chat_messages WHERE id = $1 AND reply_to IS NULL",
    )
    .bind(message_id)
    .fetch_optional(pool)
    .await?;
    let Some(channel) = channel else {
        return Ok(None);
    };
    let rows: Vec<MessageRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {MESSAGE_COLUMNS} FROM chat_messages \
         LEFT JOIN users ON users.id = chat_messages.author_id \
         WHERE chat_messages.reply_to = $1 \
         ORDER BY chat_messages.sent_at, chat_messages.id LIMIT $2"
    )))
    .bind(message_id)
    .bind(MAX_REPLIES)
    .fetch_all(pool)
    .await?;
    Ok(Some((channel, rows.into_iter().map(message).collect())))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::create_user;
    use crate::links::create_organization;
    use crate::testing::test_database;

    #[test]
    fn a_message_has_1_to_4000_characters() {
        assert_eq!(parse_text("  Ready.  ").unwrap(), "Ready.");
        assert!(matches!(parse_text("   "), Err(ChatError::InvalidText)));
        assert!(matches!(
            parse_text(&"x".repeat(4001)),
            Err(ChatError::InvalidText)
        ));
        assert_eq!(parse_text(&"ü".repeat(4000)).unwrap().chars().count(), 4000);
    }

    #[test]
    fn a_channel_name_has_1_to_80_characters_on_one_line() {
        assert_eq!(parse_name(" #proofs ").unwrap(), "proofs");
        assert_eq!(parse_name("Cover and jacket").unwrap(), "Cover and jacket");
        for wrong in ["", " # ", "two\nlines", &"x".repeat(81)] {
            assert!(
                matches!(parse_name(wrong), Err(ChatError::InvalidName)),
                "{wrong}"
            );
        }
    }

    #[tokio::test]
    async fn a_posted_message_has_its_channel_its_author_and_its_time() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = create_user(pool, "ann@example.com", "Ann", "correct horse battery")
            .await
            .unwrap();
        let general = general_channel(pool, press.id).await.unwrap();

        let message = post(pool, general, ann.id, " The proofs are ready. ", None)
            .await
            .unwrap();

        assert_eq!(message.organization, press.id);
        assert_eq!(message.channel, general);
        assert_eq!(message.author, ann.id);
        assert_eq!(message.author_name, "Ann");
        assert_eq!(message.text, "The proofs are ready.");
        assert_eq!(recent(pool, general, 100).await.unwrap(), [message]);
        assert!(matches!(
            post(pool, Uuid::now_v7(), ann.id, "Lost", None).await,
            Err(ChatError::NotFound)
        ));
    }

    #[tokio::test]
    async fn each_organization_has_general_and_its_own_channels() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let guild = create_organization(pool, "Binders Guild").await.unwrap();
        let ann = create_user(pool, "ann@example.com", "Ann", "correct horse battery")
            .await
            .unwrap();

        let proofs = create_channel(pool, press.id, ann.id, "proofs", false)
            .await
            .unwrap();
        create_channel(pool, press.id, ann.id, "Cover", false)
            .await
            .unwrap();
        let taken = create_channel(pool, press.id, ann.id, "PROOFS", false).await;
        let elsewhere = create_channel(pool, guild.id, ann.id, "proofs", false).await;

        let names: Vec<(String, bool)> = channels(pool, press.id, ann.id)
            .await
            .unwrap()
            .into_iter()
            .map(|channel| (channel.name, channel.general))
            .collect();
        assert_eq!(
            names,
            [
                ("general".to_owned(), true),
                ("Cover".to_owned(), false),
                ("proofs".to_owned(), false)
            ]
        );
        assert!(matches!(taken, Err(ChatError::NameTaken)));
        assert!(elsewhere.is_ok());
        assert_eq!(
            channel_organization(pool, proofs.id).await.unwrap(),
            Some(press.id)
        );
        assert_eq!(
            general_channel(pool, press.id).await.unwrap(),
            general_channel(pool, press.id).await.unwrap()
        );
    }

    async fn member(pool: &PgPool, organization: Uuid, email: &str, name: &str) -> Uuid {
        let user = create_user(pool, email, name, "correct horse battery")
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, 'member')",
        )
        .bind(organization)
        .bind(user.id)
        .execute(pool)
        .await
        .unwrap();
        user.id
    }

    #[tokio::test]
    async fn a_direct_conversation_is_only_for_its_members_and_comes_back() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", "Ann").await;
        let bob = member(pool, press.id, "bob@example.com", "Bob").await;
        let eve = member(pool, press.id, "eve@example.com", "Eve").await;
        let cleo = create_user(pool, "cleo@example.com", "Cleo", "correct horse battery")
            .await
            .unwrap()
            .id;

        let made = direct_channel(pool, press.id, ann, &[bob]).await.unwrap();
        let again = direct_channel(pool, press.id, bob, &[ann, ann])
            .await
            .unwrap();

        assert!(made.created);
        assert!(!again.created);
        assert_eq!(made.channel.id, again.channel.id);
        assert!(made.channel.direct);
        assert_eq!(made.channel.name, "Bob");
        assert_eq!(again.channel.name, "Ann");
        let names: Vec<&str> = made
            .channel
            .members
            .iter()
            .map(|person| person.name.as_str())
            .collect();
        assert_eq!(names, ["Ann", "Bob"]);
        let mut both = vec![ann, bob];
        both.sort_unstable();
        assert_eq!(made.members, both);
        let of_ann: Vec<(String, bool)> = channels(pool, press.id, ann)
            .await
            .unwrap()
            .into_iter()
            .map(|channel| (channel.name, channel.direct))
            .collect();
        assert_eq!(
            of_ann,
            [("general".to_owned(), false), ("Bob".to_owned(), true)]
        );
        assert_eq!(channels(pool, press.id, eve).await.unwrap().len(), 1);
        assert!(may_use(pool, made.channel.id, bob).await.unwrap());
        assert!(!may_use(pool, made.channel.id, eve).await.unwrap());
        let general = general_channel(pool, press.id).await.unwrap();
        assert!(may_use(pool, general, eve).await.unwrap());
        assert_eq!(channel_for(pool, made.channel.id, eve).await.unwrap(), None);
        for others in [vec![], vec![ann], vec![cleo]] {
            assert!(matches!(
                direct_channel(pool, press.id, ann, &others).await,
                Err(ChatError::InvalidMembers)
            ));
        }
        let group = direct_channel(pool, press.id, ann, &[bob, eve])
            .await
            .unwrap();
        assert!(group.created);
        assert_eq!(group.channel.name, "Bob, Eve");
    }

    #[tokio::test]
    async fn a_private_channel_is_only_for_its_members_and_a_member_adds_others() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", "Ann").await;
        let bob = member(pool, press.id, "bob@example.com", "Bob").await;
        let eve = member(pool, press.id, "eve@example.com", "Eve").await;
        let cleo = create_user(pool, "cleo@example.com", "Cleo", "correct horse battery")
            .await
            .unwrap()
            .id;

        let contracts = create_channel(pool, press.id, ann, "contracts", true)
            .await
            .unwrap();

        assert!(contracts.private);
        assert_eq!(contracts.members.len(), 1);
        assert!(may_use(pool, contracts.id, ann).await.unwrap());
        assert!(!may_use(pool, contracts.id, bob).await.unwrap());
        assert_eq!(channels(pool, press.id, bob).await.unwrap().len(), 1);
        assert!(matches!(
            add_members(pool, contracts.id, bob, &[bob]).await,
            Err(ChatError::NotFound)
        ));
        assert!(matches!(
            add_members(pool, contracts.id, ann, &[cleo]).await,
            Err(ChatError::NotMembers)
        ));
        let grown = add_members(pool, contracts.id, ann, &[bob, bob, ann])
            .await
            .unwrap();
        assert_eq!(grown.added, [bob]);
        let names: Vec<&str> = grown
            .channel
            .members
            .iter()
            .map(|person| person.name.as_str())
            .collect();
        assert_eq!(names, ["Ann", "Bob"]);
        assert!(may_use(pool, contracts.id, bob).await.unwrap());
        assert!(!may_use(pool, contracts.id, eve).await.unwrap());
        let open = create_channel(pool, press.id, ann, "proofs", false)
            .await
            .unwrap();
        assert!(matches!(
            add_members(pool, open.id, ann, &[eve]).await,
            Err(ChatError::NotPrivate)
        ));
        assert!(matches!(
            remove_member(pool, contracts.id, eve, bob).await,
            Err(ChatError::NotFound)
        ));
        assert!(matches!(
            remove_member(pool, contracts.id, ann, eve).await,
            Err(ChatError::NotFound)
        ));
        assert_eq!(
            remove_member(pool, contracts.id, bob, ann).await.unwrap(),
            press.id
        );
        assert!(!may_use(pool, contracts.id, ann).await.unwrap());
        assert!(matches!(
            remove_member(pool, contracts.id, bob, bob).await,
            Err(ChatError::LastMember)
        ));
    }
    #[tokio::test]
    async fn the_recent_messages_are_the_last_ones_of_their_channel() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = create_user(pool, "ann@example.com", "Ann", "correct horse battery")
            .await
            .unwrap();
        let general = general_channel(pool, press.id).await.unwrap();
        let proofs = create_channel(pool, press.id, ann.id, "proofs", false)
            .await
            .unwrap();
        for number in 1..=5 {
            post(pool, general, ann.id, &format!("Message {number}"), None)
                .await
                .unwrap();
        }
        post(pool, proofs.id, ann.id, "Elsewhere", None)
            .await
            .unwrap();

        let texts: Vec<String> = recent(pool, general, 3)
            .await
            .unwrap()
            .into_iter()
            .map(|message| message.text)
            .collect();

        assert_eq!(texts, ["Message 3", "Message 4", "Message 5"]);
        assert_eq!(recent(pool, proofs.id, 10).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_reply_stays_in_the_thread_of_a_message_of_its_channel() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = create_user(pool, "ann@example.com", "Ann", "correct horse battery")
            .await
            .unwrap();
        let general = general_channel(pool, press.id).await.unwrap();
        let proofs = create_channel(pool, press.id, ann.id, "proofs", false)
            .await
            .unwrap();
        let first = post(pool, general, ann.id, "The proofs are ready.", None)
            .await
            .unwrap();

        let reply = post(pool, general, ann.id, "Page 4 has a widow.", Some(first.id))
            .await
            .unwrap();
        post(pool, general, ann.id, "Fixed.", Some(first.id))
            .await
            .unwrap();
        let nested = post(pool, general, ann.id, "Deeper", Some(reply.id)).await;
        let elsewhere = post(pool, proofs.id, ann.id, "Wrong place", Some(first.id)).await;
        let lost = post(pool, general, ann.id, "Lost", Some(Uuid::now_v7())).await;

        assert_eq!(reply.reply_to, Some(first.id));
        assert_eq!(reply.channel, general);
        let channel = recent(pool, general, 100).await.unwrap();
        assert_eq!(channel.len(), 1);
        assert_eq!(channel[0].id, first.id);
        assert_eq!(channel[0].replies, 2);
        let (owner, thread) = replies(pool, first.id).await.unwrap().unwrap();
        assert_eq!(owner, general);
        let texts: Vec<&str> = thread.iter().map(|message| message.text.as_str()).collect();
        assert_eq!(texts, ["Page 4 has a widow.", "Fixed."]);
        for wrong in [nested, elsewhere, lost] {
            assert!(matches!(wrong, Err(ChatError::InvalidReply)), "{wrong:?}");
        }
        assert!(replies(pool, Uuid::now_v7()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn the_unread_messages_are_the_ones_of_others_after_the_last_read() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = create_user(pool, "ann@example.com", "Ann", "correct horse battery")
            .await
            .unwrap();
        let bob = create_user(pool, "bob@example.com", "Bob", "correct horse battery")
            .await
            .unwrap();
        let general = general_channel(pool, press.id).await.unwrap();
        post(pool, general, ann.id, "Before Bob came.", None)
            .await
            .unwrap();

        let first = unread(pool, general, bob.id).await.unwrap();
        let question = post(pool, general, ann.id, "Ready?", None).await.unwrap();
        post(pool, general, ann.id, "Page 4.", Some(question.id))
            .await
            .unwrap();
        post(pool, general, bob.id, "Soon.", None).await.unwrap();
        let later = unread(pool, general, bob.id).await.unwrap();
        mark_read(pool, general, bob.id).await.unwrap();
        let after = unread(pool, general, bob.id).await.unwrap();

        assert_eq!((first, later, after), (0, 2, 0));
    }
}
