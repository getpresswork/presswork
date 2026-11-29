use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::Channel;
use presswork_api::live::ChatMessage;
use sqlx::PgPool;
use uuid::Uuid;

pub(crate) const RECENT: i64 = 100;
const MAX_TEXT_CHARACTERS: usize = 4000;
const MAX_NAME_CHARACTERS: usize = 80;
const GENERAL: &str = "general";
const UNIQUE_VIOLATION: &str = "23505";

#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("a message must have 1 to 4000 characters")]
    InvalidText,
    #[error("a channel name must have 1 to 80 characters and no line breaks")]
    InvalidName,
    #[error("the organization has a channel with this name")]
    NameTaken,
    #[error("the item does not exist")]
    NotFound,
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

type MessageRow = (Uuid, Uuid, Uuid, Option<Uuid>, String, String, SqlTimestamp);
type ChannelRow = (Uuid, Uuid, String, bool, SqlTimestamp);

fn message(
    (id, organization, channel, author, author_name, text, sent_at): MessageRow,
) -> ChatMessage {
    ChatMessage {
        id,
        organization,
        author: author.unwrap_or_default(),
        author_name,
        text,
        sent_at: sent_at.to_jiff(),
        channel,
    }
}

fn channel((id, organization_id, name, general, created): ChannelRow) -> Channel {
    Channel {
        id,
        organization_id,
        name,
        general,
        created_at: created.to_jiff(),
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

pub async fn channels(pool: &PgPool, organization_id: Uuid) -> Result<Vec<Channel>, ChatError> {
    general_channel(pool, organization_id).await?;
    let rows: Vec<ChannelRow> = sqlx::query_as(
        "SELECT id, organization_id, name, general, created_at FROM chat_channels \
         WHERE organization_id = $1 ORDER BY general DESC, lower(name), id",
    )
    .bind(organization_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(channel).collect())
}

pub async fn create_channel(
    pool: &PgPool,
    organization_id: Uuid,
    author_id: Uuid,
    name: &str,
) -> Result<Channel, ChatError> {
    let name = parse_name(name)?;
    general_channel(pool, organization_id).await?;
    let row: Result<ChannelRow, sqlx::Error> = sqlx::query_as(
        "INSERT INTO chat_channels (id, organization_id, name, created_by) VALUES ($1, $2, $3, $4) \
         RETURNING id, organization_id, name, general, created_at",
    )
    .bind(Uuid::now_v7())
    .bind(organization_id)
    .bind(name)
    .bind(author_id)
    .fetch_one(pool)
    .await;
    match row {
        Ok(row) => Ok(channel(row)),
        Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some(UNIQUE_VIOLATION) => {
            Err(ChatError::NameTaken)
        }
        Err(error) => Err(error.into()),
    }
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
) -> Result<ChatMessage, ChatError> {
    let text = parse_text(text)?;
    let row: Option<MessageRow> = sqlx::query_as(
        "WITH inserted AS (\
             INSERT INTO chat_messages (id, organization_id, channel_id, author_id, text) \
             SELECT $1, organization_id, id, $3, $4 FROM chat_channels WHERE id = $2 \
             RETURNING id, organization_id, channel_id, author_id, text, sent_at) \
         SELECT inserted.id, inserted.organization_id, inserted.channel_id, inserted.author_id, \
                COALESCE(users.name, ''), inserted.text, inserted.sent_at \
         FROM inserted LEFT JOIN users ON users.id = inserted.author_id",
    )
    .bind(Uuid::now_v7())
    .bind(channel_id)
    .bind(author_id)
    .bind(text)
    .fetch_optional(pool)
    .await?;
    row.map(message).ok_or(ChatError::NotFound)
}

pub async fn recent(
    pool: &PgPool,
    channel_id: Uuid,
    limit: i64,
) -> Result<Vec<ChatMessage>, ChatError> {
    let rows: Vec<MessageRow> = sqlx::query_as(
        "SELECT id, organization_id, channel_id, author_id, name, text, sent_at FROM (\
             SELECT chat_messages.id, chat_messages.organization_id, chat_messages.channel_id, \
                    chat_messages.author_id, COALESCE(users.name, '') AS name, \
                    chat_messages.text, chat_messages.sent_at \
             FROM chat_messages LEFT JOIN users ON users.id = chat_messages.author_id \
             WHERE chat_messages.channel_id = $1 \
             ORDER BY chat_messages.sent_at DESC, chat_messages.id DESC LIMIT $2) AS recent \
         ORDER BY sent_at, id",
    )
    .bind(channel_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(message).collect())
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

        let message = post(pool, general, ann.id, " The proofs are ready. ")
            .await
            .unwrap();

        assert_eq!(message.organization, press.id);
        assert_eq!(message.channel, general);
        assert_eq!(message.author, ann.id);
        assert_eq!(message.author_name, "Ann");
        assert_eq!(message.text, "The proofs are ready.");
        assert_eq!(recent(pool, general, 100).await.unwrap(), [message]);
        assert!(matches!(
            post(pool, Uuid::now_v7(), ann.id, "Lost").await,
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

        let proofs = create_channel(pool, press.id, ann.id, "proofs")
            .await
            .unwrap();
        create_channel(pool, press.id, ann.id, "Cover")
            .await
            .unwrap();
        let taken = create_channel(pool, press.id, ann.id, "PROOFS").await;
        let elsewhere = create_channel(pool, guild.id, ann.id, "proofs").await;

        let names: Vec<(String, bool)> = channels(pool, press.id)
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
        let proofs = create_channel(pool, press.id, ann.id, "proofs")
            .await
            .unwrap();
        for number in 1..=5 {
            post(pool, general, ann.id, &format!("Message {number}"))
                .await
                .unwrap();
        }
        post(pool, proofs.id, ann.id, "Elsewhere").await.unwrap();

        let texts: Vec<String> = recent(pool, general, 3)
            .await
            .unwrap()
            .into_iter()
            .map(|message| message.text)
            .collect();

        assert_eq!(texts, ["Message 3", "Message 4", "Message 5"]);
        assert_eq!(recent(pool, proofs.id, 10).await.unwrap().len(), 1);
    }
}
