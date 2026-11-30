//! Untyped responses.
//!
//! The API adds response fields, statuses and model names without an SDK
//! release. These methods send the same native options as their typed
//! counterparts and return the server's JSON without dropping anything.

use reqwest::RequestBuilder;
use serde::Serialize;
use serde_json::Value;

use crate::client::Client;
use crate::error::{FirecrawlAPIError, FirecrawlError};
use crate::{AgentOptions, MapOptions, ScrapeOptions, SearchOptions};

impl Client {
    /// Scrapes a URL and returns the whole response envelope.
    pub async fn scrape_raw(
        &self,
        url: &str,
        options: &ScrapeOptions,
    ) -> Result<Value, FirecrawlError> {
        let body = with_origin(request_body(options, Some(("url", url)))?);
        self.post_raw("/scrape", &body, "scrape").await
    }

    /// Maps a URL and returns the whole response envelope.
    pub async fn map_raw(&self, url: &str, options: &MapOptions) -> Result<Value, FirecrawlError> {
        let body = request_body(options, Some(("url", url)))?;
        self.post_raw("/map", &body, "map").await
    }

    /// Searches the web and returns the whole response envelope.
    pub async fn search_raw(
        &self,
        query: &str,
        options: &SearchOptions,
    ) -> Result<Value, FirecrawlError> {
        let body = with_origin(request_body(options, Some(("query", query)))?);
        self.post_raw("/search", &body, "search").await
    }

    /// Starts an agent task and returns the whole response.
    pub async fn start_agent_raw(&self, options: &AgentOptions) -> Result<Value, FirecrawlError> {
        let body = request_body(options, None)?;
        self.post_raw("/agent", &body, "start agent").await
    }

    /// Reads an agent task's status. A task's own failure is not a request failure.
    pub async fn get_agent_status_raw(&self, id: &str) -> Result<Value, FirecrawlError> {
        let request = self.client.get(self.url(&format!("/agent/{id}")));
        self.send_raw(request, "agent status").await
    }

    /// Cancels an agent task and returns the whole response.
    pub async fn cancel_agent_raw(&self, id: &str) -> Result<Value, FirecrawlError> {
        let request = self.client.delete(self.url(&format!("/agent/{id}")));
        self.send_raw(request, "cancel agent").await
    }

    async fn post_raw(
        &self,
        path: &str,
        body: &Value,
        action: &str,
    ) -> Result<Value, FirecrawlError> {
        let request = self.client.post(self.url(path)).json(body);
        let value = self.send_raw(request, action).await?;
        if value.get("success") == Some(&Value::Bool(false)) {
            return Err(FirecrawlError::APIError(
                action.to_string(),
                FirecrawlAPIError {
                    success: false,
                    error: error_message(&value).unwrap_or_else(|| "no error details".to_string()),
                    code: value.get("code").and_then(Value::as_str).map(str::to_string),
                    charge_id: None,
                    requires_action: None,
                    details: value
                        .get("details")
                        .filter(|details| !details.is_null())
                        .map(|details| Box::new(details.clone())),
                },
            ));
        }
        Ok(value)
    }

    async fn send_raw(
        &self,
        request: RequestBuilder,
        action: &str,
    ) -> Result<Value, FirecrawlError> {
        let response = request
            .headers(self.prepare_headers(None))
            .send()
            .await
            .map_err(|e| FirecrawlError::HttpError(action.to_string(), e))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(FirecrawlError::ResponseParseErrorText)?;
        let value = serde_json::from_str::<Value>(&text);
        if !status.is_success() {
            let message = value
                .ok()
                .and_then(|value| error_message(&value))
                .unwrap_or_else(|| status.as_str().to_string());
            return Err(FirecrawlError::HttpRequestFailed(
                action.to_string(),
                status.as_u16(),
                message,
            ));
        }
        value.map_err(FirecrawlError::ResponseParseError)
    }
}

fn request_body(
    options: &impl Serialize,
    subject: Option<(&str, &str)>,
) -> Result<Value, FirecrawlError> {
    let mut body = serde_json::to_value(options).map_err(FirecrawlError::ResponseParseError)?;
    if let (Some(fields), Some((name, value))) = (body.as_object_mut(), subject) {
        fields.insert(name.to_string(), Value::from(value));
    }
    Ok(body)
}

fn with_origin(mut body: Value) -> Value {
    if let Some(fields) = body.as_object_mut() {
        fields
            .entry("origin")
            .or_insert_with(|| Value::from(format!("rust-sdk@{}", env!("CARGO_PKG_VERSION"))));
    }
    body
}

fn error_message(value: &Value) -> Option<String> {
    match value.get("error").or_else(|| value.get("message"))? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}
