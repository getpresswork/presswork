use std::fmt::Write as _;

use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

const STEP_SECONDS: i64 = 30;
const DIGITS: u32 = 6;
const SECRET_BYTES: usize = 20;
const RECOVERY_CODES: usize = 10;
const ISSUER: &str = "Presswork";

#[derive(Debug, thiserror::Error)]
pub enum TwoFactorError {
    #[error("start the setup of two-factor sign-in first")]
    NotStarted,
    #[error("the code is not correct")]
    WrongCode,
    #[error("the server cannot make random values: {0}")]
    Random(String),
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

fn step(now: Timestamp) -> i64 {
    now.as_second().div_euclid(STEP_SECONDS)
}

pub(crate) fn code_at(secret: &[u8], step: i64) -> u32 {
    let Ok(mut mac) = Hmac::<Sha1>::new_from_slice(secret) else {
        return u32::MAX;
    };
    mac.update(&step.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = usize::from(digest[digest.len() - 1] & 0x0f);
    let value = u32::from_be_bytes([
        digest[offset] & 0x7f,
        digest[offset + 1],
        digest[offset + 2],
        digest[offset + 3],
    ]);
    value % 10_u32.pow(DIGITS)
}

fn matching_step(secret: &[u8], code: &str, now: Timestamp, last: Option<i64>) -> Option<i64> {
    let code = code.trim().replace(' ', "");
    if code.len() != 6 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let wanted: u32 = code.parse().ok()?;
    let now = step(now);
    (now - 1..=now + 1)
        .filter(|candidate| last.is_none_or(|last| *candidate > last))
        .find(|candidate| code_at(secret, *candidate) == wanted)
}

pub(crate) fn uri(secret: &[u8], email: &str) -> String {
    let mut label = String::new();
    for byte in format!("{ISSUER}:{email}").bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~:".contains(&byte) {
            label.push(char::from(byte));
        } else {
            let _ = write!(label, "%{byte:02X}");
        }
    }
    format!(
        "otpauth://totp/{label}?secret={}&issuer={ISSUER}&algorithm=SHA1&digits={DIGITS}&period={STEP_SECONDS}",
        BASE32_NOPAD.encode(secret)
    )
}

fn random<const N: usize>() -> Result<[u8; N], TwoFactorError> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|error| TwoFactorError::Random(error.to_string()))?;
    Ok(bytes)
}

fn recovery_code() -> Result<String, TwoFactorError> {
    let text = BASE32_NOPAD.encode(&random::<7>()?).to_ascii_lowercase();
    Ok(format!("{}-{}", &text[..5], &text[5..10]))
}

fn recovery_hash(code: &str) -> Vec<u8> {
    let normal: String = code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect();
    Sha256::digest(normal.as_bytes()).to_vec()
}

pub struct Setup {
    pub secret: String,
    pub uri: String,
}

pub async fn start(pool: &PgPool, user: Uuid, email: &str) -> Result<Setup, TwoFactorError> {
    let secret = random::<SECRET_BYTES>()?;
    sqlx::query("UPDATE users SET totp_pending = $2 WHERE id = $1")
        .bind(user)
        .bind(secret.as_slice())
        .execute(pool)
        .await?;
    Ok(Setup {
        secret: BASE32_NOPAD.encode(&secret),
        uri: uri(&secret, email),
    })
}

pub async fn confirm(
    pool: &PgPool,
    user: Uuid,
    code: &str,
    now: Timestamp,
) -> Result<Vec<String>, TwoFactorError> {
    let pending: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT totp_pending FROM users WHERE id = $1")
            .bind(user)
            .fetch_optional(pool)
            .await?
            .flatten();
    let pending = pending.ok_or(TwoFactorError::NotStarted)?;
    let confirmed = matching_step(&pending, code, now, None).ok_or(TwoFactorError::WrongCode)?;
    let codes = (0..RECOVERY_CODES)
        .map(|_| recovery_code())
        .collect::<Result<Vec<_>, _>>()?;
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "UPDATE users SET totp_secret = totp_pending, totp_pending = NULL, totp_last_step = $2 \
         WHERE id = $1",
    )
    .bind(user)
    .bind(confirmed)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("DELETE FROM recovery_codes WHERE user_id = $1")
        .bind(user)
        .execute(&mut *transaction)
        .await?;
    for code in &codes {
        sqlx::query("INSERT INTO recovery_codes (user_id, code_hash) VALUES ($1, $2)")
            .bind(user)
            .bind(recovery_hash(code))
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(codes)
}

pub async fn enabled(pool: &PgPool, user: Uuid) -> Result<bool, TwoFactorError> {
    Ok(
        sqlx::query_scalar("SELECT totp_secret IS NOT NULL FROM users WHERE id = $1")
            .bind(user)
            .fetch_optional(pool)
            .await?
            .unwrap_or(false),
    )
}

pub async fn verify(
    pool: &PgPool,
    user: Uuid,
    code: &str,
    now: Timestamp,
) -> Result<bool, TwoFactorError> {
    let row: Option<(Option<Vec<u8>>, Option<i64>)> =
        sqlx::query_as("SELECT totp_secret, totp_last_step FROM users WHERE id = $1")
            .bind(user)
            .fetch_optional(pool)
            .await?;
    let Some((Some(secret), last)) = row else {
        return Ok(false);
    };
    if let Some(used) = matching_step(&secret, code, now, last) {
        let taken = sqlx::query(
            "UPDATE users SET totp_last_step = $2 WHERE id = $1 \
             AND (totp_last_step IS NULL OR totp_last_step < $2)",
        )
        .bind(user)
        .bind(used)
        .execute(pool)
        .await?;
        return Ok(taken.rows_affected() == 1);
    }
    let marked = sqlx::query(
        "UPDATE recovery_codes SET used_at = now() \
         WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL",
    )
    .bind(user)
    .bind(recovery_hash(code))
    .execute(pool)
    .await?;
    Ok(marked.rows_affected() == 1)
}

pub async fn turn_off(pool: &PgPool, user: Uuid) -> Result<(), TwoFactorError> {
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "UPDATE users SET totp_secret = NULL, totp_pending = NULL, totp_last_step = NULL \
         WHERE id = $1",
    )
    .bind(user)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("DELETE FROM recovery_codes WHERE user_id = $1")
        .bind(user)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::create_user;
    use crate::testing::test_database;

    const RFC_SECRET: &[u8] = b"12345678901234567890";

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(second).unwrap()
    }

    fn code(second: i64) -> String {
        format!("{:06}", code_at(RFC_SECRET, step(at(second))))
    }

    #[test]
    fn codes_agree_with_the_test_values_of_rfc_6238() {
        for (second, expected) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(code(second), expected, "at {second}");
        }
    }

    #[test]
    fn a_code_is_good_for_one_step_before_and_after_and_only_one_time() {
        let now = at(1_111_111_111);
        let current = code(1_111_111_111);

        assert_eq!(
            matching_step(RFC_SECRET, &current, now, None),
            Some(step(now))
        );
        assert!(matching_step(RFC_SECRET, &code(1_111_111_081), now, None).is_some());
        assert!(matching_step(RFC_SECRET, &code(1_111_111_141), now, None).is_some());
        assert_eq!(
            matching_step(RFC_SECRET, &code(1_111_111_051), now, None),
            None
        );
        assert_eq!(
            matching_step(RFC_SECRET, &current, now, Some(step(now))),
            None
        );
        for wrong in ["", "12345", "1234567", "abcdef"] {
            assert_eq!(matching_step(RFC_SECRET, wrong, now, None), None);
        }
        let spaced = format!(" {} {} ", &current[..3], &current[3..]);
        assert!(matching_step(RFC_SECRET, &spaced, now, None).is_some());
    }

    #[test]
    fn the_setup_link_names_the_issuer_and_the_account() {
        assert_eq!(
            uri(RFC_SECRET, "ann@example.com"),
            "otpauth://totp/Presswork:ann%40example.com?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ\
             &issuer=Presswork&algorithm=SHA1&digits=6&period=30"
        );
    }

    #[test]
    fn recovery_codes_are_random_and_compare_without_case_or_dashes() {
        let first = recovery_code().unwrap();
        let second = recovery_code().unwrap();

        assert_ne!(first, second);
        assert_eq!(first.len(), 11);
        assert_eq!(first.as_bytes()[5], b'-');
        assert_eq!(
            recovery_hash(&first),
            recovery_hash(&first.to_ascii_uppercase().replace('-', " "))
        );
    }

    #[tokio::test]
    async fn two_factor_needs_a_confirmed_code_and_each_code_works_one_time() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let ann = create_user(pool, "ann@example.com", "Ann", "correct horse battery")
            .await
            .unwrap();
        assert!(matches!(
            confirm(pool, ann.id, "123456", Timestamp::now()).await,
            Err(TwoFactorError::NotStarted)
        ));
        let setup = start(pool, ann.id, "ann@example.com").await.unwrap();
        let secret = BASE32_NOPAD.decode(setup.secret.as_bytes()).unwrap();
        let now = Timestamp::now();
        let current = format!("{:06}", code_at(&secret, step(now)));
        assert!(!enabled(pool, ann.id).await.unwrap());
        assert!(
            matches!(
                confirm(pool, ann.id, "000000", now).await,
                Err(TwoFactorError::WrongCode)
            ) || current == "000000"
        );

        let codes = confirm(pool, ann.id, &current, now).await.unwrap();

        assert!(enabled(pool, ann.id).await.unwrap());
        assert_eq!(codes.len(), RECOVERY_CODES);
        assert!(!verify(pool, ann.id, &current, now).await.unwrap());
        let next = at(now.as_second() + STEP_SECONDS);
        let later = format!("{:06}", code_at(&secret, step(next)));
        assert!(verify(pool, ann.id, &later, next).await.unwrap());
        assert!(verify(pool, ann.id, &codes[0], now).await.unwrap());
        assert!(!verify(pool, ann.id, &codes[0], now).await.unwrap());
        turn_off(pool, ann.id).await.unwrap();
        assert!(!enabled(pool, ann.id).await.unwrap());
        assert!(!verify(pool, ann.id, &codes[1], now).await.unwrap());
    }
}
