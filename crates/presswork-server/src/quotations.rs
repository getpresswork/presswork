use std::collections::{BTreeSet, HashMap};

use axum::extract::{DefaultBodyLimit, Path, State};
use axum::routing::post;
use axum::{Json, Router};
use presswork_api::{ApiError, Quotation, QuotationCheck, QuotationState};
use presswork_domain::Action;
use presswork_library::{EditionText, PageText};
use sqlx::PgPool;
use uuid::Uuid;

use crate::access::authorize;
use crate::http::{Caller, HttpError};
use crate::routes::AppState;

const MAX_QUOTATIONS: usize = 1000;
const MAX_CHARACTERS: usize = 10_000;
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

type PageRow = (String, Uuid, i32, String, String);

struct Source {
    edition: Uuid,
    numbers: Vec<u32>,
    labels: Vec<String>,
    text: EditionText,
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/organizations/{id}/library/quotations",
        post(check_quotations).layer(DefaultBodyLimit::max(MAX_BODY_BYTES)),
    )
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/library/quotations",
    tag = "library",
    security(("bearer" = [])),
    params(("id" = Uuid, Path, description = "The ID of the organization.")),
    request_body = [Quotation],
    responses(
        (status = 200, description = "The result for each quotation, in the same sequence. The server compares a quotation with the text of the standard edition of its work.", body = [QuotationCheck]),
        (status = 400, description = "The request has more than 1000 quotations, or a quotation has more than 10,000 characters.", body = ApiError),
        (status = 404, description = "The user is not a member of the organization.", body = ApiError)
    )
)]
pub(crate) async fn check_quotations(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Path(id): Path<Uuid>,
    Json(quotations): Json<Vec<Quotation>>,
) -> Result<Json<Vec<QuotationCheck>>, HttpError> {
    authorize(&state, id, signed.user_id, Action::ReadLibrary).await?;
    if quotations.len() > MAX_QUOTATIONS {
        return Err(HttpError::Invalid(format!(
            "A request can have {MAX_QUOTATIONS} quotations or fewer."
        )));
    }
    if quotations
        .iter()
        .any(|quotation| quotation.text.chars().count() > MAX_CHARACTERS)
    {
        return Err(HttpError::Invalid(format!(
            "A quotation can have {MAX_CHARACTERS} characters or fewer."
        )));
    }
    let checks = check(&state.database, id, quotations)
        .await
        .map_err(|error| HttpError::Internal(error.to_string()))?;
    Ok(Json(checks))
}

async fn check(
    pool: &PgPool,
    organization: Uuid,
    quotations: Vec<Quotation>,
) -> Result<Vec<QuotationCheck>, Box<dyn std::error::Error + Send + Sync>> {
    let keys: Vec<String> = quotations
        .iter()
        .map(|quotation| quotation.key.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let rows: Vec<PageRow> = sqlx::query_as(
        "SELECT works.key, editions.id, library_pages.number, library_pages.label, \
         library_pages.text FROM works \
         JOIN editions ON editions.work_id = works.id AND editions.standard \
         JOIN library_files ON library_files.edition_id = editions.id \
         JOIN library_pages ON library_pages.file_id = library_files.id \
         WHERE works.organization_id = $1 AND works.key = ANY($2) \
         ORDER BY works.key, library_pages.number",
    )
    .bind(organization)
    .bind(&keys)
    .fetch_all(pool)
    .await?;
    let checks = tokio::task::spawn_blocking(move || {
        let sources = sources(&rows);
        quotations
            .iter()
            .map(|quotation| compare(quotation, sources.get(&quotation.key)))
            .collect()
    })
    .await?;
    Ok(checks)
}

fn sources(rows: &[PageRow]) -> HashMap<String, Source> {
    let mut sources = HashMap::new();
    for of_work in rows.chunk_by(|one, other| one.0 == other.0) {
        let Some((key, edition, ..)) = of_work.first() else {
            continue;
        };
        let numbers: Vec<u32> = of_work
            .iter()
            .map(|(_, _, number, ..)| u32::try_from(*number).unwrap_or(0))
            .collect();
        let labels: Vec<String> = of_work
            .iter()
            .map(|(_, _, number, label, _)| {
                if label.is_empty() {
                    number.to_string()
                } else {
                    label.clone()
                }
            })
            .collect();
        let pages = labels
            .iter()
            .zip(of_work)
            .map(|(label, (.., text))| PageText {
                label: label.clone(),
                text: text.clone(),
            })
            .collect();
        sources.insert(
            key.clone(),
            Source {
                edition: *edition,
                numbers,
                labels,
                text: EditionText::new(pages),
            },
        );
    }
    sources
}

fn compare(quotation: &Quotation, source: Option<&Source>) -> QuotationCheck {
    let Some(source) = source else {
        return QuotationCheck {
            state: QuotationState::NoText,
            edition_id: None,
            page: None,
            label: None,
            text: None,
        };
    };
    let found = source
        .text
        .compare(&quotation.text, quotation.citation.as_deref());
    QuotationCheck {
        state: found.state,
        edition_id: Some(source.edition),
        page: found
            .page
            .and_then(|page| source.numbers.get(page).copied()),
        label: found.page.and_then(|page| source.labels.get(page).cloned()),
        text: found.text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links::create_organization;
    use crate::testing::test_database;

    fn quotation(key: &str, citation: Option<&str>, text: &str) -> Quotation {
        Quotation {
            key: key.to_owned(),
            citation: citation.map(str::to_owned),
            text: text.to_owned(),
        }
    }

    #[test]
    fn each_quotation_gets_the_page_of_its_own_work() {
        let atlas = Uuid::from_u128(1);
        let notes = Uuid::from_u128(2);
        let rows = vec![
            (
                "atlas".to_owned(),
                atlas,
                1,
                "iii".to_owned(),
                "Presses of wood came first.".to_owned(),
            ),
            (
                "atlas".to_owned(),
                atlas,
                2,
                String::new(),
                "Presses of iron came later.".to_owned(),
            ),
            (
                "notes".to_owned(),
                notes,
                1,
                "1".to_owned(),
                "Good books start with good paper.".to_owned(),
            ),
        ];

        let sources = sources(&rows);
        let check = |key: &str, citation: Option<&str>, text: &str| {
            compare(&quotation(key, citation, text), sources.get(key))
        };

        let wood = check("atlas", Some("p. iii"), "Presses of wood");
        assert_eq!(wood.state, QuotationState::Correct);
        assert_eq!(wood.edition_id, Some(atlas));
        assert_eq!((wood.page, wood.label.as_deref()), (Some(1), Some("iii")));
        let iron = check("atlas", Some("p. iii"), "Presses of iron");
        assert_eq!(iron.state, QuotationState::OtherPage);
        assert_eq!((iron.page, iron.label.as_deref()), (Some(2), Some("2")));
        assert_eq!(
            check("notes", None, "Good books start").edition_id,
            Some(notes)
        );
        assert_eq!(
            check("lost", None, "Good books start").state,
            QuotationState::NoText
        );
    }

    #[tokio::test]
    async fn the_server_reads_only_the_standard_edition_of_the_organization() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let other = create_organization(&database.pool, "Binders Guild")
            .await
            .unwrap();
        for (organization, standard, text) in [
            (press.id, true, "Good books start with good paper."),
            (press.id, false, "Good books begin with paper."),
            (other.id, true, "Nothing about it here."),
        ] {
            add_page(&database.pool, organization, standard, text).await;
        }

        let checks = check(
            &database.pool,
            press.id,
            vec![
                quotation("notes", Some("p. 7"), "Good books start"),
                quotation("notes", None, "books begin with paper"),
                quotation("lost", None, "Good books"),
            ],
        )
        .await
        .unwrap();

        assert_eq!(checks[0].state, QuotationState::Correct);
        assert_eq!(checks[0].label.as_deref(), Some("7"));
        assert_ne!(checks[1].state, QuotationState::Correct);
        assert_eq!(checks[2].state, QuotationState::NoText);
    }

    async fn add_page(pool: &PgPool, organization: Uuid, standard: bool, text: &str) {
        let work: Uuid = sqlx::query_scalar(
            "INSERT INTO works (id, organization_id, key, title) VALUES ($1, $2, 'notes', 'Notes') \
             ON CONFLICT (organization_id, key) DO UPDATE SET title = EXCLUDED.title RETURNING id",
        )
        .bind(Uuid::now_v7())
        .bind(organization)
        .fetch_one(pool)
        .await
        .unwrap();
        let (edition, file) = (Uuid::now_v7(), Uuid::now_v7());
        sqlx::query("INSERT INTO editions (id, work_id, standard) VALUES ($1, $2, $3)")
            .bind(edition)
            .bind(work)
            .bind(standard)
            .execute(pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO library_files (id, edition_id, size, sha256, pages, pages_with_text) \
             VALUES ($1, $2, 1, '\\x00', 1, 1)",
        )
        .bind(file)
        .bind(edition)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO library_pages (file_id, number, text, label) VALUES ($1, 1, $2, '7')",
        )
        .bind(file)
        .bind(text)
        .execute(pool)
        .await
        .unwrap();
    }
}
