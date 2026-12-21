use reqwest::StatusCode;
use reqwest::header::ACCEPT;

use crate::api::http_client;
use crate::live::ClientError;

pub async fn look_up(url: &str, accept: &str) -> Result<Option<String>, ClientError> {
    let response = http_client()?
        .get(url)
        .header(ACCEPT, accept)
        .send()
        .await?;
    let status = response.status();
    if status == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(ClientError::Status(status.as_u16()));
    }
    Ok(Some(response.text().await?))
}
