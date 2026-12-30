use std::time::Duration;

use anthropic::types::beta::messages::{
    BetaBase64ImageSourceMediaType, BetaContentBlock, BetaContentBlockParam, BetaEffortLevel,
    BetaFallbacksParam, BetaImageBlockParam, BetaIterationsUsageItem, BetaJsonOutputFormat,
    BetaMessage, BetaMessageParam, BetaOutputConfig, BetaStopReason, MessageCreateParams,
};
use anthropic::{ApiErrorKind, CallError, Client, ClientBuilder};
use presswork_api::{ColumnSide, MergedCell, SecondReader, TableContent, TableReader};
use serde_json::{Value, json};

use crate::models::{Models, has_fallback, highest_price, name};
use crate::price::{Price, highest_cost};

pub(crate) const MAX_ANSWER_TOKENS: u32 = 16_000;
const INSTRUCTIONS: &str = include_str!("table.txt");
const FALLBACK: &str = "server-side-fallback-2026-07-01";
const TIME: Duration = Duration::from_mins(5);

/// The connection to the API of Claude.
#[derive(Clone)]
pub struct Claude {
    client: Client,
    models: Models,
}

impl std::fmt::Debug for Claude {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Claude")
            .field("models", &self.models)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Table(TableContent),
    NoTable,
    TooLong,
    Refused,
    /// The answer does not have the form of a table.
    Broken,
}

/// What Claude read, and what it cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub outcome: Outcome,
    pub model: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// In billionths of a US dollar.
    pub cost: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Trouble {
    #[error("the API did not accept the key")]
    Key,
    #[error("the account for the API has no money or reached its own limit")]
    Money,
    #[error("the API has too many requests now")]
    Busy,
    #[error("the API does not work now: {0}")]
    Unreachable(String),
    /// The connection ended after the request started, so it can have a cost.
    #[error("the answer of the API was lost: {0}")]
    Lost(String),
    #[error("the API refused the request: {0}")]
    Request(String),
}

impl Claude {
    /// Uses the key in `ANTHROPIC_API_KEY`, or the sign-in of `ant auth login`. The server does
    /// not use this, because its key has a name of its own.
    pub fn signed_in(models: Models) -> Result<Self, Trouble> {
        let client = ClientBuilder::from_env().total_timeout(TIME).build();
        let client = client.map_err(|error| Trouble::Request(error.to_string()))?;
        Ok(Self { client, models })
    }

    /// Sends the requests to `address` in place of the API, for example in a test.
    pub fn new(key: &str, models: Models, address: Option<&str>) -> Result<Self, Trouble> {
        let mut builder = ClientBuilder::new().api_key(key).total_timeout(TIME);
        if let Some(address) = address {
            builder = builder.base_url(address);
        }
        let client = builder
            .build()
            .map_err(|error| Trouble::Request(error.to_string()))?;
        Ok(Self { client, models })
    }

    /// The most that one table can cost, in billionths of a US dollar.
    #[must_use]
    pub fn highest_cost(&self, reader: TableReader, text: &str) -> i64 {
        highest_cost(highest_price(self.models.of(reader)), text)
    }

    /// The careful reader, with the cost of the same number of tokens. There is none if both
    /// readers are the same model.
    #[must_use]
    pub fn second(&self, input_tokens: i64, output_tokens: i64) -> Option<SecondReader> {
        let model = &self.models.careful;
        (*model != self.models.quick).then(|| SecondReader {
            name: name(model),
            cost: Price::of_model(model).cost(input_tokens, output_tokens),
        })
    }

    /// Reads the table in a PNG file, which is base64. The text has the exact words of the file,
    /// or it is empty.
    pub async fn read_table(
        &self,
        reader: TableReader,
        picture: &str,
        text: &str,
    ) -> Result<Reading, Trouble> {
        let request = request(self.models.of(reader), picture, text);
        let answer = self.client.beta().messages().create(request).await;
        answer
            .map(|message| reading(&message))
            .map_err(|error| trouble(&error))
    }
}

fn request(model: &str, picture: &str, text: &str) -> MessageCreateParams {
    let picture = BetaImageBlockParam::from_base64(picture, BetaBase64ImageSourceMediaType::Png);
    let mut content: Vec<BetaContentBlockParam> = vec![picture.into()];
    if !text.trim().is_empty() {
        content.push(BetaContentBlockParam::text(format!(
            "The text of the file in this area:\n<text>\n{}\n</text>",
            text.trim_end()
        )));
    }
    let form = BetaOutputConfig::new()
        .effort(BetaEffortLevel::Medium)
        .format(BetaJsonOutputFormat::new(form()));
    let request = MessageCreateParams::new(
        model,
        [BetaMessageParam::user(content)],
        i64::from(MAX_ANSWER_TOKENS),
    )
    .system(INSTRUCTIONS)
    .output_config(form);
    if has_fallback(model) {
        request
            .add_beta(FALLBACK)
            .fallbacks(BetaFallbacksParam::Default)
    } else {
        request
    }
}

/// The JSON schema of [`TableContent`].
fn form() -> Value {
    let object = |properties: Value| {
        let names: Vec<&String> = properties
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, _)| name)
            .collect();
        json!({
            "type": "object",
            "properties": properties,
            "required": names,
            "additionalProperties": false,
        })
    };
    let list = |items: Value| json!({ "type": "array", "items": items });
    let text = json!({ "type": "string" });
    let number = json!({ "type": "integer" });
    object(json!({
        "caption": text,
        "columns": list(json!({ "type": "string", "enum": ["left", "center", "right"] })),
        "header_rows": number,
        "rows": list(list(text.clone())),
        "merged": list(object(json!({
            "row": number,
            "column": number,
            "down": number,
            "across": number,
        }))),
        "lines": list(number.clone()),
        "notes": list(text.clone()),
    }))
}

fn reading(message: &BetaMessage) -> Reading {
    let model = message.model.as_str().to_owned();
    let (input_tokens, output_tokens, cost) = used(message);
    Reading {
        outcome: outcome(message),
        model,
        input_tokens,
        output_tokens,
        cost,
    }
}

fn outcome(message: &BetaMessage) -> Outcome {
    match message.stop_reason {
        Some(BetaStopReason::Refusal) => return Outcome::Refused,
        Some(BetaStopReason::MaxTokens | BetaStopReason::ModelContextWindowExceeded) => {
            return Outcome::TooLong;
        }
        Some(BetaStopReason::EndTurn) => {}
        _ => return Outcome::Broken,
    }
    let mut text = String::new();
    for block in &message.content {
        match block {
            // The text before it is from the model that refused.
            BetaContentBlock::Fallback(_) => text.clear(),
            BetaContentBlock::Text(block) => text.push_str(&block.text),
            _ => {}
        }
    }
    match serde_json::from_str::<TableContent>(&text) {
        Ok(table) if table.rows.iter().all(Vec::is_empty) => Outcome::NoTable,
        Ok(table) => Outcome::Table(tidy(table)),
        Err(_) => Outcome::Broken,
    }
}

/// The tokens and the cost of all models that worked on the answer.
fn used(message: &BetaMessage) -> (i64, i64, i64) {
    let usage = &message.usage;
    let mut parts: Vec<(String, i64, i64)> = Vec::new();
    for part in usage.iterations.iter().flatten() {
        match part {
            BetaIterationsUsageItem::Message(part) => parts.push((
                part.model
                    .as_ref()
                    .unwrap_or(&message.model)
                    .as_str()
                    .to_owned(),
                part.input_tokens,
                part.output_tokens,
            )),
            BetaIterationsUsageItem::FallbackMessage(part) => parts.push((
                part.model.as_str().to_owned(),
                part.input_tokens,
                part.output_tokens,
            )),
            _ => {}
        }
    }
    if parts.is_empty() {
        parts.push((
            message.model.as_str().to_owned(),
            usage.input_tokens,
            usage.output_tokens,
        ));
    }
    parts.into_iter().fold(
        (0, 0, 0),
        |(input, output, cost), (model, more, written)| {
            (
                input + more,
                output + written,
                cost + Price::of_model(&model).cost(more, written),
            )
        },
    )
}

fn trouble(error: &CallError) -> Trouble {
    match error {
        CallError::Api(error) => {
            let words = error.message().unwrap_or_default().to_owned();
            match error.kind() {
                ApiErrorKind::Authentication | ApiErrorKind::PermissionDenied => Trouble::Key,
                ApiErrorKind::PaymentRequired => Trouble::Money,
                // The API reports an empty account as a request that is not correct.
                ApiErrorKind::BadRequest
                    if words.contains("credit balance") || words.contains("usage limits") =>
                {
                    Trouble::Money
                }
                ApiErrorKind::RateLimit | ApiErrorKind::Overloaded => Trouble::Busy,
                kind if kind_is_of_server(kind) => Trouble::Unreachable(words),
                _ => Trouble::Request(words),
            }
        }
        CallError::Connection(error) if error.is_connect() => {
            Trouble::Unreachable(error.to_string())
        }
        CallError::Request(error) => Trouble::Request(error.to_string()),
        error => Trouble::Lost(error.to_string()),
    }
}

fn kind_is_of_server(kind: ApiErrorKind) -> bool {
    matches!(
        kind,
        ApiErrorKind::InternalServerError
            | ApiErrorKind::ServiceUnavailable
            | ApiErrorKind::GatewayTimeout
            | ApiErrorKind::RequestTimeout
    )
}

/// Gives each row the same number of cells, and removes what does not fit in the table.
fn tidy(mut table: TableContent) -> TableContent {
    table.rows.retain(|row| !row.is_empty());
    let width = table.rows.iter().map(Vec::len).max().unwrap_or(0);
    let height = table.rows.len();
    for row in &mut table.rows {
        row.resize(width, String::new());
    }
    table.columns.resize(width, ColumnSide::Left);
    table.header_rows = table.header_rows.min(count(height));
    table.lines.retain(|line| *line <= count(height));
    table.lines.sort_unstable();
    table.lines.dedup();
    table.notes.retain(|note| !note.trim().is_empty());
    let mut merged: Vec<MergedCell> = Vec::new();
    for cell in std::mem::take(&mut table.merged) {
        if fits(cell, &table.rows) && !merged.iter().any(|other| overlap(cell, *other)) {
            merged.push(cell);
        }
    }
    table.merged = merged;
    table
}

fn count(size: usize) -> u32 {
    u32::try_from(size).unwrap_or(u32::MAX)
}

/// A merged cell must not hide the text of a different cell.
fn fits(cell: MergedCell, rows: &[Vec<String>]) -> bool {
    let width = rows.first().map_or(0, Vec::len);
    let bottom = cell.row.saturating_add(cell.down);
    let right = cell.column.saturating_add(cell.across);
    let is_larger = cell.down > 0 && cell.across > 0 && (cell.down > 1 || cell.across > 1);
    if !is_larger || bottom > count(rows.len()) || right > count(width) {
        return false;
    }
    (0..).zip(rows).all(|(row, cells)| {
        (0..).zip(cells).all(|(column, text)| {
            let inside =
                (cell.row..bottom).contains(&row) && (cell.column..right).contains(&column);
            !inside || (row, column) == (cell.row, cell.column) || text.trim().is_empty()
        })
    })
}

fn overlap(one: MergedCell, two: MergedCell) -> bool {
    one.row < two.row + two.down
        && two.row < one.row + one.down
        && one.column < two.column + two.across
        && two.column < one.column + one.across
}

#[cfg(test)]
mod tests {
    use anthropic::transport::mock::{InstantSleep, MockHttpClient};

    use super::*;

    const PICTURE: &str = "iVBORw0KGgo=";

    fn claude(mock: &MockHttpClient) -> Claude {
        let client = Client::builder()
            .api_key("test-key")
            .max_retries(0)
            .http_client(mock.clone())
            .async_sleep(InstantSleep::new())
            .build()
            .unwrap();
        Claude {
            client,
            models: Models::default(),
        }
    }

    fn message(stop: &str, content: &Value, usage: &Value) -> Value {
        json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": Models::default().quick,
            "content": content, "stop_reason": stop, "stop_sequence": null, "usage": usage,
        })
    }

    fn answer(text: &str) -> Value {
        message(
            "end_turn",
            &json!([
                { "type": "thinking", "thinking": "", "signature": "s" },
                { "type": "text", "text": text },
            ]),
            &json!({ "input_tokens": 3000, "output_tokens": 1000 }),
        )
    }

    async fn read(mock: &MockHttpClient, reader: TableReader) -> Result<Reading, Trouble> {
        claude(mock)
            .read_table(reader, PICTURE, "Paper\t90\n")
            .await
    }

    async fn outcome_of(body: Value) -> Outcome {
        let mock = MockHttpClient::new();
        mock.push_json(200, body);
        read(&mock, TableReader::Quick).await.unwrap().outcome
    }

    fn sent(mock: &MockHttpClient) -> (Value, String) {
        let requests = mock.requests();
        let body = &requests[0].body;
        let beta = requests[0].headers.get("anthropic-beta");
        let beta = beta.map(|value| value.to_str().unwrap().to_owned());
        (
            serde_json::from_slice(body).unwrap(),
            beta.unwrap_or_default(),
        )
    }

    fn table(rows: &[&[&str]]) -> TableContent {
        TableContent {
            columns: vec![ColumnSide::Left; rows[0].len()],
            rows: rows
                .iter()
                .map(|row| row.iter().map(|&text| text.to_owned()).collect())
                .collect(),
            ..TableContent::default()
        }
    }

    #[tokio::test]
    async fn a_table_comes_from_one_request_with_its_picture_and_its_text() {
        let content = TableContent {
            caption: "Paper weights".to_owned(),
            header_rows: 1,
            lines: vec![0, 1, 2],
            ..table(&[&["Use", "Weight"], &["Text", "90"]])
        };
        let mock = MockHttpClient::new();
        mock.push_json(200, answer(&serde_json::to_string(&content).unwrap()));

        let reading = read(&mock, TableReader::Quick).await.unwrap();

        assert_eq!(reading.outcome, Outcome::Table(content));
        assert_eq!((reading.input_tokens, reading.output_tokens), (3000, 1000));
        assert_eq!(reading.cost, 800_000);
        let (body, beta) = sent(&mock);
        assert_eq!(body["model"], Models::default().quick);
        assert_eq!(body["messages"][0]["content"][0]["source"]["data"], PICTURE);
        let text = body["messages"][0]["content"][1]["text"].as_str().unwrap();
        assert!(text.contains("<text>\nPaper\t90\n</text>"), "{text}");
        assert!(body.get("fallbacks").is_none());
        assert_eq!(beta, "");
    }

    #[tokio::test]
    async fn the_careful_reader_can_continue_with_a_different_model() {
        let mock = MockHttpClient::new();
        let content = serde_json::to_string(&table(&[&["Text", "90"]])).unwrap();
        mock.push_json(
            200,
            message(
                "end_turn",
                &json!([
                    { "type": "text", "text": "{\"cap" },
                    {
                        "type": "fallback",
                        "from": { "model": Models::default().careful },
                        "to": { "model": "claude-opus-4-8" },
                        "trigger": { "type": "refusal", "category": null },
                    },
                    { "type": "text", "text": content },
                ]),
                &json!({
                    "input_tokens": 3000, "output_tokens": 1000,
                    "iterations": [
                        {
                            "type": "message", "model": Models::default().careful,
                            "input_tokens": 3000, "output_tokens": 10,
                            "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0,
                        },
                        {
                            "type": "fallback_message", "model": "claude-opus-4-8",
                            "input_tokens": 3000, "output_tokens": 1000,
                            "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0,
                        },
                    ],
                }),
            ),
        );

        let reading = read(&mock, TableReader::Careful).await.unwrap();

        assert_eq!(reading.outcome, Outcome::Table(table(&[&["Text", "90"]])));
        assert_eq!((reading.input_tokens, reading.output_tokens), (6000, 1010));
        assert_eq!(reading.cost, 12_200_000 + 40_000_000);
        let (body, beta) = sent(&mock);
        assert_eq!(body["model"], Models::default().careful);
        assert_eq!(body["fallbacks"], "default");
        assert_eq!(beta, FALLBACK);
    }

    #[tokio::test]
    async fn an_answer_without_a_table_has_its_reason() {
        let none = json!({ "input_tokens": 1, "output_tokens": 1 });
        let empty = serde_json::to_string(&TableContent::default()).unwrap();

        assert_eq!(outcome_of(answer(&empty)).await, Outcome::NoTable);
        assert_eq!(outcome_of(answer("{\"rows\":")).await, Outcome::Broken);
        for (stop, outcome) in [
            ("refusal", Outcome::Refused),
            ("max_tokens", Outcome::TooLong),
            ("schema_enforcement_failed", Outcome::Broken),
        ] {
            assert_eq!(outcome_of(message(stop, &json!([]), &none)).await, outcome);
        }
    }

    #[tokio::test]
    async fn an_error_of_the_api_has_its_reason() {
        for (status, words, trouble) in [
            (401, "invalid x-api-key", Trouble::Key),
            (400, "Your credit balance is too low", Trouble::Money),
            (429, "slow down", Trouble::Busy),
            (529, "overloaded", Trouble::Busy),
            (500, "oops", Trouble::Unreachable("oops".to_owned())),
            (400, "bad image", Trouble::Request("bad image".to_owned())),
        ] {
            let mock = MockHttpClient::new();
            let error = json!({ "type": "error", "error": { "type": "error", "message": words } });
            mock.push_json(status, error);

            assert_eq!(read(&mock, TableReader::Quick).await, Err(trouble));
        }
    }

    #[test]
    fn the_form_of_the_answer_has_the_fields_of_a_table() {
        let form = form();
        let cell = MergedCell {
            row: 0,
            column: 0,
            down: 1,
            across: 2,
        };
        let names = |value: Value| -> Vec<Value> {
            let object = value.as_object().unwrap();
            object.keys().map(|name| json!(name)).collect()
        };

        assert_eq!(
            form["required"],
            json!(names(json!(TableContent::default())))
        );
        assert_eq!(
            form["properties"]["merged"]["items"]["required"],
            json!(names(json!(cell)))
        );
        assert_eq!(
            form["properties"]["columns"]["items"]["enum"],
            json!([ColumnSide::Left, ColumnSide::Center, ColumnSide::Right])
        );
    }

    #[test]
    fn a_table_with_faults_becomes_a_correct_one() {
        let merged = |row, column, down, across| MergedCell {
            row,
            column,
            down,
            across,
        };
        let mut faulty = table(&[&["Paper", "", "Feel"], &["Text", "90"], &[]]);
        faulty.columns = vec![ColumnSide::Right];
        faulty.header_rows = 9;
        faulty.lines = vec![2, 0, 7, 2];
        faulty.notes = vec![" ".to_owned(), "a) At 20 °C".to_owned()];
        faulty.merged = vec![
            merged(0, 0, 1, 2),
            merged(0, 1, 2, 1),
            merged(1, 0, 1, 2),
            merged(1, 2, 2, 1),
            merged(0, 2, 1, 1),
            merged(0, 0, 0, 3),
            merged(u32::MAX, 0, 2, 2),
        ];

        let table = tidy(faulty);

        assert_eq!(table.rows, [["Paper", "", "Feel"], ["Text", "90", ""]]);
        assert_eq!(
            table.columns,
            [ColumnSide::Right, ColumnSide::Left, ColumnSide::Left]
        );
        assert_eq!(table.header_rows, 2);
        assert_eq!(table.lines, [0, 2]);
        assert_eq!(table.notes, ["a) At 20 °C"]);
        assert_eq!(table.merged, [merged(0, 0, 1, 2)]);
    }

    #[test]
    fn a_log_does_not_get_the_key() {
        let claude = Claude::new("secret-key", Models::default(), None).unwrap();

        assert!(!format!("{claude:?}").contains("secret"));
    }
}
