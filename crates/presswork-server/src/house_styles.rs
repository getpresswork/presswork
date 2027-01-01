use axum::extract::{DefaultBodyLimit, Path, State};
use axum::routing::get;
use axum::{Json, Router};
use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{ApiError, HouseStyleChange, HouseStyleText, MAX_HOUSE_STYLE_BYTES};
use presswork_domain::Action;
use presswork_language::HouseStyle;
use sqlx::PgPool;
use uuid::Uuid;

use crate::access::authorize;
use crate::http::{Caller, HttpError};
use crate::routes::AppState;

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/organizations/{id}/house-style",
        get(read_house_style)
            .put(write_house_style)
            .layer(DefaultBodyLimit::max(2 * MAX_HOUSE_STYLE_BYTES)),
    )
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/house-style",
    tag = "organizations",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    responses(
        (status = 200, description = "The house style rules of the organization, in the format of presswork-style.toml. The text is empty if the organization has no rules.", body = HouseStyleText),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn read_house_style(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<HouseStyleText>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadProjects).await?;
    let style = find(&state.database, id)
        .await
        .map_err(|error| HttpError::Internal(error.to_string()))?;
    Ok(Json(style))
}

#[utoipa::path(
    put,
    path = "/api/v1/organizations/{id}/house-style",
    tag = "organizations",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = HouseStyleChange,
    responses(
        (status = 200, description = "The new house style rules of the organization.", body = HouseStyleText),
        (status = 400, description = "The rules are not valid, or the text is too large.", body = ApiError),
        (status = 403, description = "Only an administrator can change the rules.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn write_house_style(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(change): Json<HouseStyleChange>,
) -> Result<Json<HouseStyleText>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ManageProjects).await?;
    check(&change.text).map_err(HttpError::Invalid)?;
    let saved = save(&state.database, id, signed.user_id, &change.text)
        .await
        .map_err(|error| HttpError::Internal(error.to_string()))?;
    Ok(Json(saved))
}

pub(crate) fn check(text: &str) -> Result<(), String> {
    if text.len() > MAX_HOUSE_STYLE_BYTES {
        return Err(format!(
            "The house style is larger than {} KiB.",
            MAX_HOUSE_STYLE_BYTES / 1024
        ));
    }
    HouseStyle::parse(text)
        .map(drop)
        .map_err(|error| sentence(&error.to_string()))
}

fn sentence(text: &str) -> String {
    let mut characters = text.chars();
    let mut sentence: String = characters
        .next()
        .map(char::to_uppercase)
        .into_iter()
        .flatten()
        .chain(characters)
        .collect();
    if !sentence.ends_with('.') {
        sentence.push('.');
    }
    sentence
}

pub(crate) async fn find(pool: &PgPool, organization: Uuid) -> Result<HouseStyleText, sqlx::Error> {
    let row: Option<(String, SqlTimestamp, Option<String>)> = sqlx::query_as(
        "SELECT house_styles.text, house_styles.updated_at, users.name FROM house_styles \
         LEFT JOIN users ON users.id = house_styles.updated_by \
         WHERE house_styles.organization_id = $1",
    )
    .bind(organization)
    .fetch_optional(pool)
    .await?;
    Ok(
        row.map_or_else(HouseStyleText::default, |(text, updated, name)| {
            HouseStyleText {
                text,
                updated_at: Some(updated.to_jiff()),
                updated_by_name: name,
            }
        }),
    )
}

pub(crate) async fn save(
    pool: &PgPool,
    organization: Uuid,
    user: Uuid,
    text: &str,
) -> Result<HouseStyleText, sqlx::Error> {
    sqlx::query(
        "INSERT INTO house_styles (organization_id, text, updated_by) VALUES ($1, $2, $3) \
         ON CONFLICT (organization_id) DO UPDATE SET text = EXCLUDED.text, \
         updated_by = EXCLUDED.updated_by, updated_at = now()",
    )
    .bind(organization)
    .bind(text)
    .bind(user)
    .execute(pool)
    .await?;
    find(pool, organization).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::create_user;
    use crate::links::create_organization;
    use crate::testing::test_database;

    #[test]
    fn only_valid_rules_of_a_normal_size_pass_the_check() {
        assert_eq!(check(""), Ok(()));
        assert_eq!(check("[[rule]]\ntext = \"colour\"\n"), Ok(()));
        assert_eq!(
            check("[[rule]]\npattern = \"(\"\n"),
            Err(
                "Rule 1 of the house style is not valid: its pattern is not valid: unclosed group."
                    .to_owned()
            )
        );
        assert!(
            check(&"#".repeat(MAX_HOUSE_STYLE_BYTES + 1))
                .is_err_and(|message| message.contains("64 KiB"))
        );
    }

    #[tokio::test]
    async fn the_rules_of_an_organization_change_and_keep_their_author() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let other = create_organization(&database.pool, "Binders Guild")
            .await
            .unwrap();
        let ann = create_user(
            &database.pool,
            "ann@example.com",
            "Ann",
            "correct horse battery",
        )
        .await
        .unwrap();

        let empty = find(&database.pool, press.id).await.unwrap();
        save(&database.pool, press.id, ann.id, "[[rule]]\ntext = \"a\"\n")
            .await
            .unwrap();
        let saved = save(&database.pool, press.id, ann.id, "[[rule]]\ntext = \"b\"\n")
            .await
            .unwrap();

        assert_eq!(empty, HouseStyleText::default());
        assert_eq!(saved.text, "[[rule]]\ntext = \"b\"\n");
        assert_eq!(saved.updated_by_name.as_deref(), Some("Ann"));
        assert!(saved.updated_at.is_some());
        assert_eq!(find(&database.pool, press.id).await.unwrap(), saved);
        assert_eq!(
            find(&database.pool, other.id).await.unwrap(),
            HouseStyleText::default()
        );
    }
}
