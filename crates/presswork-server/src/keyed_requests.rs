//! A request with a key runs only one time.
//!
//! A client that gets no answer cannot know if the server made the item. It sends the request
//! again with the same key, and gets the answer to the first request.

use axum::body::{Body, to_bytes};
use axum::extract::{FromRequestParts, Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use presswork_api::IDEMPOTENCY_KEY;
use sqlx::PgPool;
use uuid::Uuid;

use crate::http::{Caller, HttpError};
use crate::routes::AppState;

const MAX_ANSWER_BYTES: usize = 1024 * 1024;
const JSON: &str = "application/json";

enum Start {
    First,
    Runs,
    Answered(Response),
}

pub(crate) async fn once(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let key = request
        .headers()
        .get(IDEMPOTENCY_KEY)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<Uuid>().ok());
    let Some(key) = key.filter(|_| request.method() == Method::POST) else {
        return next.run(request).await;
    };
    let (mut parts, body) = request.into_parts();
    let caller = Caller::from_request_parts(&mut parts, &state).await;
    let request = Request::from_parts(parts, body);
    let Ok(Caller(signed)) = caller else {
        return next.run(request).await;
    };
    let user = signed.user_id;
    match start(&state.database, user, key).await {
        Ok(Start::First) => {}
        Ok(Start::Runs) => return HttpError::InProgress.into_response(),
        Ok(Start::Answered(answer)) => return answer,
        Err(error) => return HttpError::Internal(error.to_string()).into_response(),
    }
    // The task continues when the client closes the connection. Without it, the item could be
    // stored and its answer not.
    let run = tokio::spawn(async move {
        let answer = next.run(request).await;
        keep(&state.database, user, key, answer).await
    });
    run.await
        .unwrap_or_else(|error| HttpError::Internal(error.to_string()).into_response())
}

async fn start(pool: &PgPool, user: Uuid, key: Uuid) -> Result<Start, sqlx::Error> {
    sqlx::query("DELETE FROM keyed_requests WHERE started_at < now() - INTERVAL '30 days'")
        .execute(pool)
        .await?;
    let started = sqlx::query(
        "INSERT INTO keyed_requests (user_id, key) VALUES ($1, $2) \
         ON CONFLICT (user_id, key) DO UPDATE SET started_at = now() \
         WHERE keyed_requests.status IS NULL \
         AND keyed_requests.started_at < now() - INTERVAL '1 minute'",
    )
    .bind(user)
    .bind(key)
    .execute(pool)
    .await?;
    if started.rows_affected() == 1 {
        return Ok(Start::First);
    }
    let known: Option<(Option<i16>, Option<Vec<u8>>)> =
        sqlx::query_as("SELECT status, answer FROM keyed_requests WHERE user_id = $1 AND key = $2")
            .bind(user)
            .bind(key)
            .fetch_optional(pool)
            .await?;
    let Some((Some(status), Some(answer))) = known else {
        return Ok(Start::Runs);
    };
    let status = u16::try_from(status)
        .ok()
        .and_then(|status| StatusCode::from_u16(status).ok())
        .unwrap_or(StatusCode::OK);
    Ok(Start::Answered(
        (status, [(CONTENT_TYPE, JSON)], answer).into_response(),
    ))
}

/// Keeps the answer. A request that failed changed nothing, so the same key can try again.
async fn keep(pool: &PgPool, user: Uuid, key: Uuid, answer: Response) -> Response {
    let (parts, body) = answer.into_parts();
    let status = i16::try_from(parts.status.as_u16()).unwrap_or_default();
    if !parts.status.is_success() {
        let forgotten = sqlx::query("DELETE FROM keyed_requests WHERE user_id = $1 AND key = $2")
            .bind(user)
            .bind(key)
            .execute(pool)
            .await;
        note(forgotten);
        return Response::from_parts(parts, body);
    }
    let bytes = match to_bytes(body, MAX_ANSWER_BYTES).await {
        Ok(bytes) => bytes,
        Err(error) => return HttpError::Internal(error.to_string()).into_response(),
    };
    let kept = sqlx::query(
        "UPDATE keyed_requests SET status = $3, answer = $4 WHERE user_id = $1 AND key = $2",
    )
    .bind(user)
    .bind(key)
    .bind(status)
    .bind(bytes.as_ref())
    .execute(pool)
    .await;
    note(kept);
    Response::from_parts(parts, Body::from(bytes))
}

fn note<T>(result: Result<T, sqlx::Error>) {
    if let Err(error) = result {
        tracing::error!(%error, "The answer to a request with a key was not kept");
    }
}

#[cfg(test)]
mod tests {
    use presswork_api::NewTask;
    use presswork_client::{Api, ClientError};

    use super::*;
    use crate::testing::{serve, test_database};
    use crate::{accounts, links, sessions, work};

    const KEY: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00f1);
    const PASSWORD: &str = "correct horse battery";

    struct Press {
        api: Api,
        ann: String,
        ann_id: Uuid,
        bob: String,
        project: Uuid,
        channel: Uuid,
    }

    async fn press(pool: &PgPool) -> Press {
        let organization = links::create_organization(pool, "Field Press")
            .await
            .unwrap()
            .id;
        let mut people = Vec::new();
        for email in ["ann@example.com", "bob@example.com"] {
            let user = accounts::create_user(pool, email, "Someone", PASSWORD)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO memberships (organization_id, user_id, role) \
                 VALUES ($1, $2, 'administrator')",
            )
            .bind(organization)
            .bind(user.id)
            .execute(pool)
            .await
            .unwrap();
            let (token, _) = sessions::start(pool, user.id, "Laptop").await.unwrap();
            people.push((user.id, token));
        }
        let [(ann_id, ann), (_, bob)] = <[_; 2]>::try_from(people).unwrap();
        let project = work::create_project(pool, organization, "Field Notes")
            .await
            .unwrap()
            .id;
        let state = AppState::new(pool.clone(), crate::library::Library::in_memory().unwrap());
        let api = Api::new(&serve(crate::router(state)).await).unwrap();
        let channel = api.channels(&ann, organization).await.unwrap()[0].id;
        Press {
            api,
            ann,
            ann_id,
            bob,
            project,
            channel,
        }
    }

    fn cover() -> NewTask {
        NewTask {
            title: "Draw the cover".to_owned(),
            description: String::new(),
            assignee_id: None,
            due_date: None,
            checklist: Vec::new(),
        }
    }

    #[tokio::test]
    async fn a_repeated_request_with_the_same_key_makes_one_item() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let once = press.api.once(KEY);

        let first = once.create_task(&press.ann, press.project, &cover()).await;
        let again = once.create_task(&press.ann, press.project, &cover()).await;

        assert_eq!(first.unwrap(), again.unwrap());
        let tasks = press.api.tasks(&press.ann, press.project).await.unwrap();
        assert_eq!(tasks.len(), 1);
    }

    #[tokio::test]
    async fn the_same_text_without_a_key_makes_two_items() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;

        for _ in 0..2 {
            press
                .api
                .create_task(&press.ann, press.project, &cover())
                .await
                .unwrap();
        }

        let tasks = press.api.tasks(&press.ann, press.project).await.unwrap();
        assert_eq!(tasks.len(), 2);
    }

    #[tokio::test]
    async fn the_same_key_of_two_users_makes_two_items() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let once = press.api.once(KEY);

        for token in [&press.ann, &press.bob] {
            once.create_task(token, press.project, &cover())
                .await
                .unwrap();
        }

        let tasks = press.api.tasks(&press.ann, press.project).await.unwrap();
        assert_eq!(tasks.len(), 2);
    }

    #[tokio::test]
    async fn a_refused_request_can_be_sent_again_with_its_key() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let once = press.api.once(KEY);
        let long = "a".repeat(presswork_api::MAX_CHAT_CHARACTERS + 1);

        let refused = once
            .post_chat_message(&press.ann, press.channel, &long, None)
            .await;
        let sent = once
            .post_chat_message(&press.ann, press.channel, "Shorter.", None)
            .await;

        assert!(
            matches!(&refused, Err(ClientError::Refused { code, .. }) if code == "invalid_request"),
            "{refused:?}"
        );
        assert_eq!(sent.unwrap().text, "Shorter.");
    }

    #[tokio::test]
    async fn a_request_waits_while_the_first_one_runs_and_repeats_an_interrupted_one() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let once = press.api.once(KEY);
        assert!(matches!(
            start(&database.pool, press.ann_id, KEY).await,
            Ok(Start::First)
        ));

        let early = once.create_task(&press.ann, press.project, &cover()).await;
        sqlx::query("UPDATE keyed_requests SET started_at = now() - INTERVAL '2 minutes'")
            .execute(&database.pool)
            .await
            .unwrap();
        let later = once.create_task(&press.ann, press.project, &cover()).await;

        assert!(
            matches!(&early, Err(ClientError::Refused { code, .. }) if code == "in_progress"),
            "{early:?}"
        );
        assert!(later.is_ok());
    }

    #[tokio::test]
    async fn old_keys_go_away() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let once = press.api.once(KEY);
        once.create_task(&press.ann, press.project, &cover())
            .await
            .unwrap();
        sqlx::query("UPDATE keyed_requests SET started_at = now() - INTERVAL '31 days'")
            .execute(&database.pool)
            .await
            .unwrap();

        press
            .api
            .once(Uuid::from_u128(1))
            .create_task(&press.ann, press.project, &cover())
            .await
            .unwrap();

        let kept: Vec<Uuid> = sqlx::query_scalar("SELECT key FROM keyed_requests")
            .fetch_all(&database.pool)
            .await
            .unwrap();
        assert_eq!(kept, [Uuid::from_u128(1)]);
    }
}
