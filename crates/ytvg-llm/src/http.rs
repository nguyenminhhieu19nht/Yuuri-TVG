use crate::provider::Provider;
use anyhow::{Result, anyhow, bail, ensure};
use reqwest::{Client, RequestBuilder, StatusCode, header::RETRY_AFTER, redirect::Policy};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, SystemTime},
};
use tokio::time::{Instant, sleep};
use ytvg_core::Keys;

#[derive(Default)]
struct State {
    next_key: usize,
    cooldown: Option<(Instant, Duration)>,
    throttles: u32,
}

pub(crate) struct Http {
    remote: Option<Client>,
    local: Option<Client>,
    states: HashMap<&'static str, State>,
    #[cfg(test)]
    pub endpoints: HashMap<&'static str, String>,
}

impl Http {
    pub fn new() -> Self {
        // A redirect must never forward a provider's custom API-key header or a crop.
        let client = || {
            Client::builder()
                .user_agent(concat!("YuuriTVG/", env!("CARGO_PKG_VERSION")))
                .redirect(Policy::none())
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(30))
        };
        Self {
            remote: client().build().ok(),
            local: client().no_proxy().build().ok(),
            states: HashMap::new(),
            #[cfg(test)]
            endpoints: HashMap::new(),
        }
    }

    pub fn endpoint(&self, p: &Provider) -> Result<(&Client, &str)> {
        #[cfg(test)]
        if let Some(url) = self.endpoints.get(p.id) {
            return Ok((self.local.as_ref().unwrap(), url));
        }
        let client = if p.local() { &self.local } else { &self.remote };
        Ok((
            client
                .as_ref()
                .ok_or_else(|| anyhow!("HTTP initialization failed"))?,
            p.url,
        ))
    }

    pub async fn send(
        &mut self,
        p: &Provider,
        keys: &Keys,
        template: RequestBuilder,
    ) -> Result<Value> {
        let state = self.states.entry(p.id).or_default();
        if let Some((start, delay)) = state.cooldown {
            let left = delay.saturating_sub(start.elapsed());
            ensure!(
                left.is_zero(),
                "provider cooling down, retry in {}s",
                left.as_secs().saturating_add(1)
            );
        }

        let mut seen = HashSet::new();
        let mut tokens: Vec<_> = keys
            .get(p.id)
            .into_iter()
            .flatten()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && seen.insert(*s))
            .collect();
        if p.id == "google" {
            tokens.clear();
        }
        if tokens.is_empty() {
            ensure!(p.local() || p.id == "google", "API key required");
            tokens.push("");
        }

        let mut rejected = 0;
        let mut retries = 0;
        loop {
            let request = template
                .try_clone()
                .ok_or_else(|| anyhow!("invalid request"))?;
            let index = state.next_key % tokens.len();
            let token = tokens[index];
            let request = match p.id {
                "gemini" => request.header("x-goog-api-key", token),
                "claude" => request.header("x-api-key", token),
                _ if token.is_empty() => request,
                _ => request.bearer_auth(token),
            };
            // Never forward reqwest errors (URLs can contain OCR text) or remote error bodies.
            let (error, delay) = match request.send().await {
                Ok(response) => {
                    let status = response.status();
                    if status.is_success() {
                        state.next_key = index + 1;
                        state.throttles = 0;
                        state.cooldown = None;
                        return read_response(response).await;
                    }
                    let wait = response
                        .headers()
                        .get(RETRY_AFTER)
                        .and_then(|s| s.to_str().ok())
                        .and_then(retry_after);
                    let error = anyhow!("HTTP {}", status.as_u16());
                    // A 429 may be account-wide. Do not use a different key to bypass it.
                    if status == StatusCode::TOO_MANY_REQUESTS {
                        let delay = wait
                            .unwrap_or(Duration::from_secs(2 << state.throttles))
                            .max(Duration::from_secs(1));
                        state.throttles = (state.throttles + 1).min(5);
                        state.cooldown = Some((Instant::now(), delay));
                        bail!("HTTP 429, retry in {}s", delay.as_secs_f64().ceil());
                    }
                    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)
                        && wait.is_none()
                    {
                        rejected += 1;
                        state.next_key = index + 1;
                        if rejected < tokens.len() {
                            continue;
                        }
                    }
                    if !matches!(status.as_u16(), 408 | 500 | 502 | 503 | 504 | 529) {
                        state.cooldown = wait.map(|d| (Instant::now(), d));
                        return Err(error);
                    }
                    (error, wait)
                }
                Err(e) if e.is_builder() => bail!("invalid request or API key format"),
                // A POST may already have been billed. Only replay transport failures known
                // to precede request delivery, or a free Google GET.
                Err(e) if p.id != "google" && !e.is_connect() => {
                    state.cooldown = Some((Instant::now(), Duration::from_secs(5)));
                    if e.is_timeout() {
                        bail!("request timed out");
                    }
                    bail!("network error");
                }
                Err(e) if e.is_timeout() => (anyhow!("request timed out"), None),
                Err(_) => (anyhow!("network error"), None),
            };
            let delay = delay.unwrap_or(Duration::from_millis(250 << retries));
            state.cooldown = Some((Instant::now(), delay));
            if retries == 1 || delay > Duration::from_secs(2) {
                state.cooldown = Some((Instant::now(), delay.max(Duration::from_secs(5))));
                return Err(error);
            }
            retries += 1;
            sleep(delay).await;
        }
    }
}

// Enforce the same bound on streamed responses without a Content-Length header.
async fn read_response(mut response: reqwest::Response) -> Result<Value> {
    const LIMIT: usize = 1024 * 1024;
    ensure!(
        response.content_length().unwrap_or(0) <= LIMIT as u64,
        "response too large"
    );
    let mut data = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| anyhow!("incomplete response"))?
    {
        ensure!(chunk.len() <= LIMIT - data.len(), "response too large");
        data.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&data).map_err(|_| anyhow!("invalid JSON response"))
}

pub(crate) fn retry_after(value: &str) -> Option<Duration> {
    if let Ok(seconds) = value.trim().parse() {
        return Some(Duration::from_secs(seconds));
    }
    Some(
        httpdate::parse_http_date(value)
            .ok()?
            .duration_since(SystemTime::now())
            .unwrap_or_default(),
    )
}
