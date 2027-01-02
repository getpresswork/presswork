//! Claude for the persons of an organization: who can use it, what it costs, and the tables
//! that it reads.

use std::time::Duration;

use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use data_encoding::BASE64;
use presswork_ai::{Claude, Outcome, Trouble, monthly_limit};
use presswork_api::{
    ApiError, AuditAction, ClaudeAccess, ClaudeAccount, ClaudeLimit, ClaudePermit, ClaudePerson,
    ClaudeState, LiftState, LiftedTable, MAX_MONTHLY_LIMIT, MAX_PICTURE_BYTES,
    MAX_TABLE_TEXT_CHARACTERS, Permission, TableContent, TablePicture, TableReader,
};
use presswork_domain::Action;
use serde::Deserialize;
use sqlx::PgPool;
use sqlx::types::Json as SqlJson;
use uuid::Uuid;

use crate::access::{authorize, authorize_project, internal};
use crate::http::{Caller, HttpError};
use crate::permissions;
use crate::routes::{AppState, note};

const MAX_BODY_BYTES: usize = MAX_PICTURE_BYTES + 4 * MAX_TABLE_TEXT_CHARACTERS + 16 * 1024;
/// The API makes a larger picture smaller, and its words become difficult to read.
const MAX_SIDE: u32 = 2_576;
const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
const PNG_HEADER_BYTES: usize = 24;
/// The start of this month, in UTC.
const MONTH: &str = "date_trunc('month', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'";
const LONGEST_REQUEST: Duration = Duration::from_mins(10);

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/organizations/{id}/claude", get(get_claude))
        .route(
            "/api/v1/organizations/{id}/claude/limit",
            put(change_claude_limit),
        )
        .route(
            "/api/v1/organizations/{id}/claude/people/{user}",
            put(permit_claude),
        )
        .route(
            "/api/v1/organizations/{id}/claude/tables",
            post(lift_table).layer(DefaultBodyLimit::max(MAX_BODY_BYTES)),
        )
        .route("/api/v1/claude/tables/{id}", get(get_lifted_table))
}

#[derive(Deserialize)]
pub(crate) struct Place {
    project: Option<Uuid>,
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/claude",
    tag = "claude",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("project" = Option<Uuid>, Query, description = "The open project, in which the user can have a permission for some days.")
    ),
    responses(
        (status = 200, description = "Whether the user can use Claude now. An administrator also gets the costs of this month.", body = ClaudeState),
        (status = 404, description = "The organization does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn get_claude(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Query(place): Query<Place>,
) -> Result<Json<ClaudeState>, HttpError> {
    let user = signed.user_id;
    let access = access(&state, id, user, place.project).await?;
    let account = match authorize(&state, id, user, Action::ManageMembers).await {
        Ok(()) => Some(account(&state.database, id).await.map_err(internal)?),
        Err(HttpError::Forbidden) => None,
        Err(error) => return Err(error),
    };
    Ok(Json(ClaudeState { access, account }))
}

#[utoipa::path(
    put,
    path = "/api/v1/organizations/{id}/claude/limit",
    tag = "claude",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = ClaudeLimit,
    responses(
        (status = 200, description = "The costs of this month with the new limit.", body = ClaudeAccount),
        (status = 400, description = "The limit is more than 10,000 US dollars.", body = ApiError),
        (status = 403, description = "Only administrators change the limit.", body = ApiError),
        (status = 404, description = "The organization does not exist for this user.", body = ApiError)
    )
)]
pub(crate) async fn change_claude_limit(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(limit): Json<ClaudeLimit>,
) -> Result<Json<ClaudeAccount>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    let cents = i32::try_from(limit.monthly_limit)
        .ok()
        .filter(|_| limit.monthly_limit <= MAX_MONTHLY_LIMIT)
        .ok_or_else(|| {
            HttpError::Invalid("The limit is more than 10,000 US dollars.".to_owned())
        })?;
    sqlx::query("UPDATE organizations SET claude_monthly_limit = $2 WHERE id = $1")
        .bind(id)
        .bind(cents)
        .execute(&state.database)
        .await
        .map_err(internal)?;
    Ok(Json(account(&state.database, id).await.map_err(internal)?))
}

#[utoipa::path(
    put,
    path = "/api/v1/organizations/{id}/claude/people/{user}",
    tag = "claude",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("user" = Uuid, Path, description = "The ID of the member.")
    ),
    request_body = ClaudePermit,
    responses(
        (status = 200, description = "The costs of this month and the persons.", body = ClaudeAccount),
        (status = 403, description = "Only administrators permit Claude to a member.", body = ApiError),
        (status = 404, description = "The person is not a member.", body = ApiError)
    )
)]
pub(crate) async fn permit_claude(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path((id, person)): Path<(Uuid, Uuid)>,
    Json(permit): Json<ClaudePermit>,
) -> Result<Json<ClaudeAccount>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageMembers).await?;
    let changed: Option<(String, bool)> = sqlx::query_as(
        "UPDATE memberships SET claude = $3 FROM users, memberships AS before \
         WHERE memberships.organization_id = $1 AND memberships.user_id = $2 \
         AND users.id = memberships.user_id AND before.user_id = memberships.user_id \
         AND before.organization_id = memberships.organization_id \
         RETURNING users.name, before.claude",
    )
    .bind(id)
    .bind(person)
    .bind(permit.permitted)
    .fetch_optional(&state.database)
    .await
    .map_err(internal)?;
    let (name, before) = changed.ok_or(HttpError::NotFound)?;
    if before != permit.permitted {
        let action = if permit.permitted {
            AuditAction::PermissionAllowed
        } else {
            AuditAction::PermissionRefused
        };
        let detail = Permission::UseClaude.as_str();
        note(&state, id, Some(signed.user_id), action, &name, detail).await;
    }
    Ok(Json(account(&state.database, id).await.map_err(internal)?))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/claude/tables",
    tag = "claude",
    security(("bearer" = [])),
    params(
        ("id" = Uuid, Path, description = "The ID of the organization."),
        ("Idempotency-Key" = Option<Uuid>, Header, description = "A UUID of your own. If you send the same request again with this key, the server reads the table one time.")
    ),
    request_body = TablePicture,
    responses(
        (status = 202, description = "Claude reads the table. Ask for it again with its ID. If the table can cost more than the rest of the money of this month, the state is `over_limit`.", body = LiftedTable),
        (status = 400, description = "The picture is not a PNG file with sides of 2,576 pixels or less, or the text is too long.", body = ApiError),
        (status = 403, description = "The user cannot use Claude.", body = ApiError),
        (status = 404, description = "The organization or the project does not exist for this user.", body = ApiError),
        (status = 409, description = "The server has no key for the API, or Claude is off.", body = ApiError)
    )
)]
pub(crate) async fn lift_table(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(request): Json<TablePicture>,
) -> Result<(StatusCode, Json<LiftedTable>), HttpError> {
    let user = signed.user_id;
    match access(&state, id, user, request.project_id).await? {
        ClaudeAccess::Ready | ClaudeAccess::LimitReached => {}
        ClaudeAccess::NoKey => return Err(conflict("The server has no key for Claude.")),
        ClaudeAccess::Off => return Err(conflict("Claude is off in this organization.")),
        ClaudeAccess::NotPermitted | ClaudeAccess::Unknown => return Err(HttpError::Forbidden),
    }
    let Some(claude) = state.claude.clone() else {
        return Err(conflict("The server has no key for Claude."));
    };
    if !is_picture(&request.picture) {
        return Err(HttpError::Invalid(format!(
            "The picture must be a PNG file with sides of {MAX_SIDE} pixels or less."
        )));
    }
    if request.text.chars().count() > MAX_TABLE_TEXT_CHARACTERS {
        return Err(HttpError::Invalid(format!(
            "The text has more than {MAX_TABLE_TEXT_CHARACTERS} characters."
        )));
    }
    let highest = claude.highest_cost(request.reader, &request.text);
    let table = reserve(&state.database, id, user, &request, highest)
        .await
        .map_err(internal)?;
    if table.state == LiftState::Runs {
        tokio::spawn(read(state.database.clone(), claude, table.id, request));
    }
    Ok((StatusCode::ACCEPTED, Json(table)))
}

#[utoipa::path(
    get,
    path = "/api/v1/claude/tables/{id}",
    tag = "claude",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the table.")),
    responses(
        (status = 200, description = "The table, or its state while Claude reads it. The server keeps the table for one day.", body = LiftedTable),
        (status = 404, description = "The user did not ask for this table.", body = ApiError)
    )
)]
pub(crate) async fn get_lifted_table(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<LiftedTable>, HttpError> {
    lifted(&state.database, state.claude.as_ref(), id, signed.user_id)
        .await
        .map_err(internal)?
        .map(Json)
        .ok_or(HttpError::NotFound)
}

fn conflict(words: &str) -> HttpError {
    HttpError::Conflict(words.to_owned())
}

/// Whether an administrator permitted Claude to the member without an end.
pub(crate) async fn is_permitted(
    pool: &PgPool,
    organization: Uuid,
    user: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM memberships \
         WHERE organization_id = $1 AND user_id = $2 AND claude)",
    )
    .bind(organization)
    .bind(user)
    .fetch_one(pool)
    .await
}

async fn access(
    state: &AppState,
    organization: Uuid,
    user: Uuid,
    project: Option<Uuid>,
) -> Result<ClaudeAccess, HttpError> {
    authorize(state, organization, user, Action::ReadProjects).await?;
    let is_ready = match project {
        Some(project) => {
            let owner = authorize_project(state, project, user, Action::ReadProjects).await?;
            if owner != organization {
                return Err(HttpError::NotFound);
            }
            let permission = Permission::UseClaude;
            permissions::state_of(state, organization, project, user, permission)
                .await?
                .allowed
        }
        None => match authorize(state, organization, user, Action::UseClaude).await {
            Ok(()) => true,
            Err(HttpError::Forbidden) => is_permitted(&state.database, organization, user)
                .await
                .map_err(internal)?,
            Err(error) => return Err(error),
        },
    };
    let Some(claude) = &state.claude else {
        return Ok(ClaudeAccess::NoKey);
    };
    let (limit, spent) = money(&state.database, organization)
        .await
        .map_err(internal)?;
    // A person does not ask for a function that is off for all persons.
    Ok(if limit == 0 {
        ClaudeAccess::Off
    } else if !is_ready {
        ClaudeAccess::NotPermitted
    } else if spent + claude.highest_cost(TableReader::Quick, "") > monthly_limit(limit) {
        ClaudeAccess::LimitReached
    } else {
        ClaudeAccess::Ready
    })
}

/// The limit in cents and the costs of this month in billionths of a US dollar.
async fn money<'a>(
    database: impl sqlx::PgExecutor<'a>,
    organization: Uuid,
) -> Result<(u32, i64), sqlx::Error> {
    let query = format!(
        "SELECT claude_monthly_limit, (SELECT COALESCE(sum(cost), 0)::bigint FROM claude_requests \
         WHERE organization_id = $1 AND created_at >= {MONTH}) \
         FROM organizations WHERE id = $1"
    );
    let (limit, spent): (i32, i64) = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(organization)
        .fetch_one(database)
        .await?;
    Ok((u32::try_from(limit).unwrap_or_default(), spent))
}

async fn account(pool: &PgPool, organization: Uuid) -> Result<ClaudeAccount, sqlx::Error> {
    let (monthly_limit, spent) = money(pool, organization).await?;
    let query = format!(
        "SELECT users.id, users.name, memberships.role = 'administrator', memberships.claude, \
         count(claude_requests.id), COALESCE(sum(claude_requests.cost), 0)::bigint \
         FROM memberships JOIN users ON users.id = memberships.user_id \
         LEFT JOIN claude_requests ON claude_requests.user_id = users.id \
         AND claude_requests.organization_id = $1 AND claude_requests.created_at >= {MONTH} \
         WHERE memberships.organization_id = $1 \
         GROUP BY users.id, users.name, memberships.role, memberships.claude \
         ORDER BY lower(users.name), users.id"
    );
    let rows: Vec<(Uuid, String, bool, bool, i64, i64)> =
        sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(organization)
            .fetch_all(pool)
            .await?;
    let people = rows
        .into_iter()
        .map(
            |(user_id, name, administrator, permitted, tables, spent)| ClaudePerson {
                user_id,
                name,
                administrator,
                permitted: administrator || permitted,
                tables: u32::try_from(tables).unwrap_or(u32::MAX),
                spent,
            },
        )
        .collect();
    Ok(ClaudeAccount {
        monthly_limit,
        spent,
        people,
    })
}

/// The start of a PNG file has its width and its height.
fn is_picture(picture: &str) -> bool {
    let start = picture
        .get(..PNG_HEADER_BYTES / 3 * 4)
        .and_then(|start| BASE64.decode(start.as_bytes()).ok());
    let Some((start, sides)) = start
        .as_deref()
        .and_then(|start| start.split_at_checked(16))
    else {
        return false;
    };
    let sides = sides.as_chunks::<4>().0;
    picture.len() <= MAX_PICTURE_BYTES
        && start == PNG_START
        && sides
            .iter()
            .all(|side| (1..=MAX_SIDE).contains(&u32::from_be_bytes(*side)))
        && BASE64.decode_len(picture.len()).is_ok()
        && picture
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
}

/// Keeps the highest possible cost for the table, so that two requests at the same time do not
/// spend more than the limit.
async fn reserve(
    pool: &PgPool,
    organization: Uuid,
    user: Uuid,
    request: &TablePicture,
    highest: i64,
) -> Result<LiftedTable, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SELECT FROM organizations WHERE id = $1 FOR UPDATE")
        .bind(organization)
        .execute(&mut *transaction)
        .await?;
    let (limit, spent) = money(&mut *transaction, organization).await?;
    let mut table = LiftedTable {
        id: Uuid::now_v7(),
        state: LiftState::OverLimit,
        reader: request.reader,
        cost: None,
        table: None,
        second: None,
    };
    if spent.saturating_add(highest) > monthly_limit(limit) {
        return Ok(table);
    }
    sqlx::query(
        "UPDATE claude_requests SET answer = NULL \
         WHERE answer IS NOT NULL AND created_at < now() - INTERVAL '1 day'",
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO claude_requests (id, organization_id, user_id, project_id, reader, cost) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(table.id)
    .bind(organization)
    .bind(user)
    .bind(request.project_id)
    .bind(request.reader.as_str())
    .bind(highest)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    table.state = LiftState::Runs;
    Ok(table)
}

struct End {
    state: LiftState,
    table: Option<TableContent>,
    /// Without a known cost, the highest possible one stays.
    cost: Option<i64>,
    model: Option<String>,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
}

impl End {
    fn without_table(state: LiftState, cost: Option<i64>) -> Self {
        Self {
            state,
            table: None,
            cost,
            model: None,
            input_tokens: None,
            output_tokens: None,
        }
    }
}

async fn read(pool: PgPool, claude: Claude, id: Uuid, request: TablePicture) {
    let answer = claude
        .read_table(request.reader, &request.picture, &request.text)
        .await;
    let end = match answer {
        Ok(reading) => {
            let (state, table) = match reading.outcome {
                Outcome::Table(table) => (LiftState::Done, Some(table)),
                Outcome::NoTable => (LiftState::NoTable, None),
                Outcome::TooLong => (LiftState::TooLong, None),
                Outcome::Refused => (LiftState::Refused, None),
                Outcome::Broken => (LiftState::Failed, None),
            };
            End {
                state,
                table,
                cost: Some(reading.cost),
                model: Some(reading.model),
                input_tokens: Some(reading.input_tokens),
                output_tokens: Some(reading.output_tokens),
            }
        }
        Err(trouble) => {
            tracing::warn!(%trouble, "Claude did not read a table");
            match trouble {
                Trouble::Key | Trouble::Money => End::without_table(LiftState::Account, Some(0)),
                Trouble::Busy | Trouble::Unreachable(_) => {
                    End::without_table(LiftState::Busy, Some(0))
                }
                Trouble::Request(_) => End::without_table(LiftState::Failed, Some(0)),
                Trouble::Lost(_) => End::without_table(LiftState::Failed, None),
            }
        }
    };
    if let Err(error) = finish(&pool, id, end).await {
        tracing::error!(%error, "The server cannot store a table that Claude read");
    }
}

async fn finish(pool: &PgPool, id: Uuid, end: End) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE claude_requests SET state = $2, answer = $3, cost = COALESCE($4, cost), \
         model = $5, input_tokens = $6, output_tokens = $7, ended_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(end.state.as_str())
    .bind(end.table.map(SqlJson))
    .bind(end.cost)
    .bind(end.model)
    .bind(end.input_tokens)
    .bind(end.output_tokens)
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Row {
    reader: String,
    state: String,
    cost: i64,
    answer: Option<SqlJson<TableContent>>,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
}

async fn lifted(
    pool: &PgPool,
    claude: Option<&Claude>,
    id: Uuid,
    user: Uuid,
) -> Result<Option<LiftedTable>, sqlx::Error> {
    // A server that stops does not end its requests.
    let row: Option<Row> = sqlx::query_as(
        "SELECT reader, CASE WHEN state = 'runs' \
         AND created_at < now() - make_interval(secs => $3) THEN 'failed' ELSE state END AS state, \
         cost, answer, input_tokens, output_tokens FROM claude_requests WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(user)
    .bind(LONGEST_REQUEST.as_secs_f64())
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| {
        let state = LiftState::parse(&row.state);
        let reader = TableReader::parse(&row.reader);
        let tokens = row.input_tokens.zip(row.output_tokens);
        LiftedTable {
            id,
            state,
            reader,
            cost: (state != LiftState::Runs).then_some(row.cost),
            table: row.answer.map(|SqlJson(table)| table),
            second: tokens
                .filter(|_| reader == TableReader::Quick)
                .and_then(|(input, output)| claude?.second(input, output)),
        }
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::response::IntoResponse;
    use presswork_api::{ColumnSide, NewPermissionRequest, PermissionAnswer};
    use presswork_client::{Api, ClientError};
    use serde_json::{Value, json};
    use tokio::sync::Semaphore;

    use super::*;
    use crate::library::Library;
    use crate::testing::{TestDatabase, serve, test_database};
    use crate::{accounts, links, sessions, work};

    const TABLE_COST: i64 = 3_000 * 100 + 1_000 * 500;

    /// Takes the place of the API: it counts the requests and gives the same answer to each.
    #[derive(Clone)]
    struct FakeApi {
        status: StatusCode,
        answer: Value,
        requests: Arc<Mutex<usize>>,
        /// Each answer needs one permit.
        permits: Arc<Semaphore>,
    }

    impl FakeApi {
        fn with(status: StatusCode, answer: Value) -> Self {
            Self {
                status,
                answer,
                requests: Arc::default(),
                permits: Arc::new(Semaphore::new(Semaphore::MAX_PERMITS)),
            }
        }

        fn table() -> Self {
            Self::with(
                StatusCode::OK,
                json!({
                    "id": "msg_1", "type": "message", "role": "assistant",
                    "model": "claude-haiku-5-5", "stop_reason": "end_turn", "stop_sequence": null,
                    "usage": { "input_tokens": 3000, "output_tokens": 1000 },
                    "content": [{ "type": "text", "text": json!(content()).to_string() }],
                }),
            )
        }

        /// Gives no answer until the test adds a permit.
        fn waiting(self) -> Self {
            Self {
                permits: Arc::new(Semaphore::new(0)),
                ..self
            }
        }

        async fn start(&self) -> Claude {
            let api = self.clone();
            let answer = move || async move {
                *api.requests.lock().unwrap() += 1;
                api.permits.acquire().await.unwrap().forget();
                (api.status, Json(api.answer)).into_response()
            };
            let address = serve(Router::new().route("/v1/messages", post(answer))).await;
            Claude::new("test-key", presswork_ai::Models::default(), Some(&address)).unwrap()
        }

        fn requests(&self) -> usize {
            *self.requests.lock().unwrap()
        }
    }

    fn content() -> TableContent {
        TableContent {
            columns: vec![ColumnSide::default(); 2],
            header_rows: 1,
            rows: vec![
                vec!["Paper".to_owned(), "Weight".to_owned()],
                vec!["Text".to_owned(), "90".to_owned()],
            ],
            ..TableContent::default()
        }
    }

    struct Press {
        api: Api,
        organization: Uuid,
        project: Uuid,
        ann: String,
        bob: String,
        bob_id: Uuid,
        database: TestDatabase,
    }

    impl Press {
        /// Ann is an administrator, and Bob is a member.
        async fn new(claude: Option<Claude>) -> Option<Self> {
            let database = test_database().await?;
            let pool = &database.pool;
            let organization = links::create_organization(pool, "Field Press")
                .await
                .unwrap();
            let mut people = Vec::new();
            for (name, role) in [("Ann", "administrator"), ("Bob", "member")] {
                let email = format!("{name}@example.com");
                let user = accounts::create_user(pool, &email, name, "correct horse battery")
                    .await
                    .unwrap();
                sqlx::query(
                    "INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, $3)",
                )
                .bind(organization.id)
                .bind(user.id)
                .bind(role)
                .execute(pool)
                .await
                .unwrap();
                let (token, _) = sessions::start(pool, user.id, "Laptop").await.unwrap();
                people.push((user.id, token));
            }
            let [(_, ann), (bob_id, bob)] = <[_; 2]>::try_from(people).unwrap();
            let project = work::create_project(pool, organization.id, "Field Notes")
                .await
                .unwrap();
            let state = AppState::new(pool.clone(), Library::in_memory().unwrap());
            let router = crate::router(state.with_claude(claude));
            let api = Api::new(&serve(router).await).unwrap();
            api.set_claude_limit(&ann, organization.id, 500)
                .await
                .unwrap();
            Some(Self {
                api,
                organization: organization.id,
                project: project.id,
                ann,
                bob,
                bob_id,
                database,
            })
        }

        async fn access(&self, token: &str, project: Option<Uuid>) -> ClaudeAccess {
            let state = self.api.claude(token, self.organization, project).await;
            state.unwrap().access
        }

        async fn account(&self) -> ClaudeAccount {
            let state = self.api.claude(&self.ann, self.organization, None).await;
            state.unwrap().account.unwrap()
        }

        async fn lift(
            &self,
            token: &str,
            picture: &TablePicture,
        ) -> Result<LiftedTable, ClientError> {
            let organization = self.organization;
            let mut table = self.api.lift_table(token, organization, picture).await?;
            while table.state == LiftState::Runs {
                tokio::time::sleep(Duration::from_millis(5)).await;
                table = self.api.lifted_table(token, table.id).await?;
            }
            Ok(table)
        }
    }

    fn png(width: u32, height: u32) -> String {
        let sides = [width.to_be_bytes(), height.to_be_bytes()].concat();
        BASE64.encode(&[PNG_START, &sides, &[8, 0, 0, 0, 0]].concat())
    }

    fn picture() -> TablePicture {
        TablePicture {
            picture: png(1_200, 800),
            text: "Paper\tWeight\nText\t90\n".to_owned(),
            reader: TableReader::Quick,
            project_id: None,
        }
    }

    fn refusal<T: std::fmt::Debug>(result: Result<T, ClientError>) -> String {
        match result.unwrap_err() {
            ClientError::Refused { code, .. } => code,
            error => error.to_string(),
        }
    }

    #[tokio::test]
    async fn a_new_organization_has_no_money_for_claude() {
        let Some(database) = test_database().await else {
            return;
        };

        let organization = links::create_organization(&database.pool, "Field Press")
            .await
            .unwrap();

        let (limit, spent) = money(&database.pool, organization.id).await.unwrap();
        assert_eq!((limit, spent), (0, 0));
    }

    #[tokio::test]
    async fn an_administrator_lifts_a_table_and_sees_its_cost() {
        let fake = FakeApi::table();
        let Some(press) = Press::new(Some(fake.start().await)).await else {
            return;
        };

        let table = press.lift(&press.ann, &picture()).await.unwrap();

        assert_eq!(table.state, LiftState::Done);
        assert_eq!(table.table, Some(content()));
        assert_eq!(table.cost, Some(TABLE_COST));
        assert_eq!(fake.requests(), 1);
        let account = press.account().await;
        assert_eq!((account.monthly_limit, account.spent), (500, TABLE_COST));
        let people: Vec<_> = account
            .people
            .iter()
            .map(|person| (person.name.as_str(), person.permitted, person.tables))
            .collect();
        assert_eq!(people, [("Ann", true, 1), ("Bob", false, 0)]);
    }

    #[tokio::test]
    async fn a_member_uses_claude_only_after_an_administrator_permits_it() {
        let fake = FakeApi::table();
        let Some(press) = Press::new(Some(fake.start().await)).await else {
            return;
        };
        let (api, organization) = (&press.api, press.organization);

        assert_eq!(
            press.access(&press.bob, None).await,
            ClaudeAccess::NotPermitted
        );
        assert_eq!(
            refusal(press.lift(&press.bob, &picture()).await),
            "forbidden"
        );
        let own = api
            .permit_claude(&press.bob, organization, press.bob_id, true)
            .await;
        assert_eq!(refusal(own), "forbidden");
        assert_eq!(fake.requests(), 0);

        api.permit_claude(&press.ann, organization, press.bob_id, true)
            .await
            .unwrap();
        assert_eq!(press.access(&press.bob, None).await, ClaudeAccess::Ready);
        let table = press.lift(&press.bob, &picture()).await.unwrap();
        assert_eq!(table.state, LiftState::Done);
        assert_eq!(
            refusal(api.lifted_table(&press.ann, table.id).await),
            "not_found"
        );
        let state = api.claude(&press.bob, organization, None).await.unwrap();
        assert_eq!(state.account, None);

        api.permit_claude(&press.ann, organization, press.bob_id, false)
            .await
            .unwrap();
        assert_eq!(
            refusal(press.lift(&press.bob, &picture()).await),
            "forbidden"
        );
        let details: Vec<(String, String)> =
            sqlx::query_as("SELECT action, detail FROM audit_events ORDER BY created_at, id")
                .fetch_all(&press.database.pool)
                .await
                .unwrap();
        let use_claude = |action: &str| (action.to_owned(), "use_claude".to_owned());
        assert_eq!(
            details,
            [
                use_claude("permission_allowed"),
                use_claude("permission_refused")
            ]
        );
    }

    #[tokio::test]
    async fn a_request_permits_claude_in_one_project_for_a_week() {
        let fake = FakeApi::table();
        let Some(press) = Press::new(Some(fake.start().await)).await else {
            return;
        };
        let request = NewPermissionRequest {
            permission: Permission::UseClaude,
            reason: "The tables of chapter 3".to_owned(),
        };
        let project = Some(press.project);

        press
            .api
            .request_permission(&press.bob, press.project, &request)
            .await
            .unwrap();
        assert_eq!(
            press.access(&press.bob, project).await,
            ClaudeAccess::NotPermitted
        );
        let id = sqlx::query_scalar("SELECT id FROM permission_requests")
            .fetch_one(&press.database.pool)
            .await
            .unwrap();
        press
            .api
            .answer_permission_request(&press.ann, id, PermissionAnswer::Week)
            .await
            .unwrap();

        assert_eq!(press.access(&press.bob, project).await, ClaudeAccess::Ready);
        assert_eq!(
            press.access(&press.bob, None).await,
            ClaudeAccess::NotPermitted
        );
        let in_project = TablePicture {
            project_id: project,
            ..picture()
        };
        let table = press.lift(&press.bob, &in_project).await.unwrap();
        assert_eq!(table.state, LiftState::Done);
        assert_eq!(
            refusal(press.lift(&press.bob, &picture()).await),
            "forbidden"
        );
    }

    #[tokio::test]
    async fn the_limit_of_the_month_holds_also_for_requests_at_the_same_time() {
        let fake = FakeApi::table().waiting();
        let Some(press) = Press::new(Some(fake.start().await)).await else {
            return;
        };
        let (api, organization) = (&press.api, press.organization);
        // One table can cost up to 0.87 cents, so two of them at the same time are too many.
        let account = api
            .set_claude_limit(&press.ann, organization, 1)
            .await
            .unwrap();
        assert_eq!(account.monthly_limit, 1);

        let first_picture = picture();
        let (first, second) = tokio::join!(
            press
                .api
                .lift_table(&press.ann, organization, &first_picture),
            press
                .api
                .lift_table(&press.ann, organization, &first_picture),
        );

        let mut states = [first.unwrap().state, second.unwrap().state];
        states.sort_by_key(|state| *state == LiftState::OverLimit);
        assert_eq!(states, [LiftState::Runs, LiftState::OverLimit]);
        let careful = TablePicture {
            reader: TableReader::Careful,
            ..picture()
        };
        let careful = press.lift(&press.ann, &careful).await.unwrap();
        assert_eq!(careful.state, LiftState::OverLimit);
        assert_eq!(
            refusal(api.lifted_table(&press.ann, careful.id).await),
            "not_found"
        );
    }

    #[tokio::test]
    async fn the_costs_of_the_last_month_do_not_count() {
        let fake = FakeApi::table();
        let Some(press) = Press::new(Some(fake.start().await)).await else {
            return;
        };
        let pool = &press.database.pool;
        press.lift(&press.ann, &picture()).await.unwrap();
        let spend = |cost: i64, days: i32| {
            sqlx::query(
                "UPDATE claude_requests SET cost = $1, \
                 created_at = now() - make_interval(days => $2)",
            )
            .bind(cost)
            .bind(days)
            .execute(pool)
        };

        spend(5_000_000_000, 0).await.unwrap();
        assert_eq!(
            press.access(&press.ann, None).await,
            ClaudeAccess::LimitReached
        );
        spend(5_000_000_000, 32).await.unwrap();
        assert_eq!(press.access(&press.ann, None).await, ClaudeAccess::Ready);
        assert_eq!(press.account().await.spent, 0);

        // The table itself stays for one day.
        press.lift(&press.ann, &picture()).await.unwrap();
        let kept: Vec<bool> = sqlx::query_scalar(
            "SELECT answer IS NOT NULL FROM claude_requests ORDER BY created_at",
        )
        .fetch_all(pool)
        .await
        .unwrap();
        assert_eq!(kept, [false, true]);
    }

    #[tokio::test]
    async fn only_an_administrator_changes_the_limit_and_zero_turns_claude_off() {
        let fake = FakeApi::table();
        let Some(press) = Press::new(Some(fake.start().await)).await else {
            return;
        };
        let (api, organization) = (&press.api, press.organization);

        let member = api.set_claude_limit(&press.bob, organization, 0).await;
        let too_high = api
            .set_claude_limit(&press.ann, organization, MAX_MONTHLY_LIMIT + 1)
            .await;
        api.set_claude_limit(&press.ann, organization, 0)
            .await
            .unwrap();

        assert_eq!(refusal(member), "forbidden");
        assert_eq!(refusal(too_high), "invalid_request");
        assert_eq!(press.access(&press.ann, None).await, ClaudeAccess::Off);
        assert_eq!(press.access(&press.bob, None).await, ClaudeAccess::Off);
        assert_eq!(
            refusal(press.lift(&press.ann, &picture()).await),
            "conflict"
        );
        assert_eq!(fake.requests(), 0);
    }

    #[tokio::test]
    async fn a_server_without_a_key_reads_no_table() {
        let Some(press) = Press::new(None).await else {
            return;
        };

        assert_eq!(press.access(&press.ann, None).await, ClaudeAccess::NoKey);
        assert_eq!(
            refusal(press.lift(&press.ann, &picture()).await),
            "conflict"
        );
    }

    #[tokio::test]
    async fn only_the_picture_of_a_table_goes_to_claude() {
        let fake = FakeApi::table();
        let Some(press) = Press::new(Some(fake.start().await)).await else {
            return;
        };
        let with = |picture: String| TablePicture {
            picture,
            ..self::picture()
        };

        for picture in [
            with(String::new()),
            with(BASE64.encode(b"GIF89a and more bytes than the start of a PNG file")),
            with(png(MAX_SIDE + 1, 800)),
            with(png(1_200, 0)),
            with(format!("{}\"}}]", png(1_200, 800))),
            TablePicture {
                text: "a".repeat(MAX_TABLE_TEXT_CHARACTERS + 1),
                ..self::picture()
            },
        ] {
            let result = press.lift(&press.ann, &picture).await;
            assert_eq!(refusal(result), "invalid_request", "{picture:?}");
        }
        assert_eq!(fake.requests(), 0);
        assert_eq!(press.account().await.spent, 0);
    }

    #[tokio::test]
    async fn an_error_of_the_api_costs_nothing_and_has_its_reason() {
        for (code, state) in [
            (StatusCode::UNAUTHORIZED, LiftState::Account),
            (StatusCode::BAD_REQUEST, LiftState::Failed),
        ] {
            let error = json!({ "type": "error", "error": { "type": "error", "message": "No" } });
            let fake = FakeApi::with(code, error);
            let Some(press) = Press::new(Some(fake.start().await)).await else {
                return;
            };

            let table = press.lift(&press.ann, &picture()).await.unwrap();

            assert_eq!(table.state, state);
            assert_eq!((table.cost, table.table), (Some(0), None));
            assert_eq!(press.account().await.spent, 0);
        }
    }

    #[tokio::test]
    async fn a_request_that_a_stopped_server_left_ends_after_ten_minutes() {
        let Some(press) = Press::new(None).await else {
            return;
        };
        let pool = &press.database.pool;
        let id = Uuid::from_u128(7);
        sqlx::query(
            "INSERT INTO claude_requests (id, organization_id, user_id, reader, cost) \
             VALUES ($1, $2, $3, 'quick', 9)",
        )
        .bind(id)
        .bind(press.organization)
        .bind(press.bob_id)
        .execute(pool)
        .await
        .unwrap();

        let runs = press.api.lifted_table(&press.bob, id).await.unwrap();
        sqlx::query("UPDATE claude_requests SET created_at = now() - INTERVAL '11 minutes'")
            .execute(pool)
            .await
            .unwrap();
        let ended = press.api.lifted_table(&press.bob, id).await.unwrap();

        assert_eq!((runs.state, runs.cost), (LiftState::Runs, None));
        assert_eq!((ended.state, ended.cost), (LiftState::Failed, Some(9)));
    }
}
