use super::{client, url_host, Credentials};
use crate::diagnostics;
use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde_json::{json, Value};
use std::{future::Future, time::Duration};

const START_RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(3)];

pub(super) fn build_request(
    credentials: &Credentials,
    method: Method,
    path: &str,
) -> Result<RequestBuilder, String> {
    let url = format!("https://{}{}", url_host(&credentials.host)?, path);
    Ok(client()?
        .request(method, url)
        .header("hue-application-key", &credentials.app_key))
}

pub(super) async fn decode(response: Response) -> Result<Value, String> {
    let status = response.status();
    let parsed = response.json::<Value>().await;
    let errors = parsed
        .as_ref()
        .ok()
        .and_then(|value| value["errors"].as_array());
    if !status.is_success() || errors.is_some_and(|items| !items.is_empty()) {
        let detail = errors
            .into_iter()
            .flatten()
            .find_map(|error| {
                error["description"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
            })
            .map(diagnostics::sanitize);
        let message = format!("Le Hue Bridge a refusé la commande (HTTP {status})");
        return Err(match detail {
            Some(detail) => format!("{message} : {detail}"),
            None => format!("{message}."),
        });
    }
    parsed.map_err(|_| "La réponse du Hue Bridge est illisible.".to_owned())
}

pub(super) async fn start(credentials: &Credentials, area_id: &str) -> Result<(), String> {
    let path = format!("/clip/v2/resource/entertainment_configuration/{area_id}");
    retry_start(
        || async {
            build_request(credentials, Method::PUT, &path)?
                .json(&json!({ "action": "start" }))
                .send()
                .await
                .map_err(|e| format!("Le Hue Bridge est injoignable : {}", e.without_url()))
        },
        &START_RETRY_DELAYS,
    )
    .await
}

async fn retry_start<F: Future<Output = Result<Response, String>>>(
    mut send: impl FnMut() -> F,
    delays: &[Duration],
) -> Result<(), String> {
    let mut remaining = delays.iter();
    loop {
        let response = send().await?;
        let status = response.status();
        let result = decode(response).await.map(|_| ());
        if status == StatusCode::INTERNAL_SERVER_ERROR {
            if let (Err(message), Some(delay)) = (&result, remaining.next()) {
                diagnostics::warn("sync.start.retry", message);
                tokio::time::sleep(*delay).await;
                continue;
            }
        }
        return result;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    async fn sequence(replies: &[(u16, &str)]) -> (usize, Result<(), String>) {
        let attempts = Cell::new(0);
        let result = retry_start(
            || {
                let index = attempts.get();
                attempts.set(index + 1);
                let (status, body) = replies[index.min(replies.len() - 1)];
                let response = tauri::http::Response::builder()
                    .status(status)
                    .body(body.to_owned())
                    .unwrap();
                std::future::ready(Ok(response.into()))
            },
            &[Duration::ZERO; 2],
        )
        .await;
        (attempts.get(), result)
    }

    #[tokio::test]
    async fn transient_start_error_recovers() {
        assert_eq!(
            sequence(&[(500, ""), (200, r#"{"errors":[]}"#)]).await,
            (2, Ok(()))
        );
    }

    #[tokio::test]
    async fn persistent_non_json_error_retains_status_and_stops_retrying() {
        let (attempts, result) = sequence(&[(500, "<html>error</html>")]).await;
        assert_eq!(attempts, 3);
        assert!(result.unwrap_err().contains("500"));
    }

    #[tokio::test]
    async fn permanent_refusals_include_sanitized_reason_without_retrying() {
        for status in [403, 200] {
            let (attempts, result) = sequence(&[(
                status,
                r#"{"errors":[{"description":"busy token=secret"}]}"#,
            )])
            .await;
            let message = result.unwrap_err();
            assert_eq!(attempts, 1);
            assert!(message.contains("busy") && !message.contains("secret"));
        }
    }
}
