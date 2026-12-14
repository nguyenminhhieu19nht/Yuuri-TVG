//! Asynchronous translation for OCR blocks and Gemini image crops.

mod cache;
mod http;
mod opus;
mod protocol;
mod provider;
mod text;

pub use provider::providers;

use anyhow::{Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use cache::Cache;
use http::Http;
use provider::Provider;
use sha2::Digest;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
use text::Part;
use ytvg_core::{Config, Keys};

/// Reuse one router per translation session to retain context, cooldowns and cached results.
pub struct Router {
    opus: Option<opus::Worker>,
    http: Http,
    cache: Cache,
    history_scope: [u8; 32],
    recent: Vec<String>,
    fast: bool,
}

impl Router {
    pub fn new(dir: &Path) -> Self {
        Self {
            opus: None,
            http: Http::new(),
            cache: Cache::new(dir),
            history_scope: [0; 32],
            recent: Vec::new(),
            fast: false,
        }
    }

    /// Start loading the local model concurrently with the first capture.
    pub fn prepare_live(&mut self, cfg: &Config) -> Result<()> {
        self.fast = cfg.live_fast;
        if cfg.provider == "opus" && self.opus.is_none() {
            self.opus = Some(opus::Worker::start()?);
        }
        Ok(())
    }

    /// Retains block order, including duplicate and blank OCR results. Only explicitly
    /// configured fallback providers can receive input after a primary failure.
    pub async fn translate(
        &mut self,
        cfg: &Config,
        keys: &Keys,
        texts: &[String],
    ) -> Result<Vec<String>> {
        self.cache.set_persistent(cfg.persistent_cache).await;
        let limit = if cfg.provider == "google" || cfg.fallbacks.iter().any(|id| id == "google") {
            protocol::GOOGLE_BYTES
        } else {
            6000
        };
        let blocks: Vec<_> = texts.iter().map(|s| Part::split(s, cfg, limit)).collect();
        let mut seen = HashSet::new();
        let sources: Vec<_> = blocks
            .iter()
            .flatten()
            .filter_map(|part| match part {
                Part::Template { source, .. } if seen.insert(source.as_str()) => {
                    Some(source.as_str())
                }
                _ => None,
            })
            .collect();
        let mut results = HashMap::new();
        let mut errors = Vec::new();
        let mut tried = Vec::new();
        for id in std::iter::once(&cfg.provider).chain(&cfg.fallbacks) {
            if results.len() == sources.len() {
                break;
            }
            let Some(p) = Provider::get(id) else {
                errors.push("unknown provider".to_owned());
                continue;
            };
            if tried.contains(&p.id) {
                continue;
            }
            tried.push(p.id);
            if let Err(error) = self
                .translate_with(p, cfg, keys, &sources, &mut results)
                .await
            {
                errors.push(format!("{}: {error}", p.id));
            }
        }
        // Preserve completed batches even when a later request failed.
        self.cache.flush().await;
        if results.len() != sources.len() {
            bail!("{}", errors.join("; "))
        }
        blocks
            .iter()
            .map(|parts| Part::render(parts, &results))
            .collect()
    }

    async fn translate_with<'a>(
        &mut self,
        p: &Provider,
        cfg: &Config,
        keys: &Keys,
        texts: &[&'a str],
        results: &mut HashMap<&'a str, String>,
    ) -> Result<()> {
        let mut scope = cache::scope(p, cfg);
        if self.fast && p.id == "opus" {
            scope.update(b"\0greedy");
        }
        let history_scope = scope.clone().finalize().into();
        let mut recent = if self.history_scope == history_scope {
            self.recent.clone()
        } else {
            Vec::new()
        };
        let mut missing = Vec::new();
        for &text in texts {
            if results.contains_key(text) {
                continue;
            }
            let key = STANDARD_NO_PAD.encode(
                scope
                    .clone()
                    .chain_update(b"\0text\0")
                    .chain_update(text)
                    .finalize(),
            );
            if let Some(hit) = self.cache.get(&key).filter(|line| text::valid(text, line)) {
                results.insert(text, hit);
                continue;
            }
            missing.push((text, key));
        }
        let byte_limit = if p.id == "google" {
            protocol::GOOGLE_BYTES
        } else {
            8192
        };
        let mut pending = missing.as_slice();
        let mut batch_limit = 32;
        while !pending.is_empty() {
            let mut batch = Vec::new();
            let mut bytes = 0;
            for (text, _) in pending.iter().take(batch_limit) {
                if !batch.is_empty() && bytes + text.len() > byte_limit {
                    break;
                }
                batch.push(*text);
                bytes += text.len() + 1;
            }
            let translated = if p.id == "opus" {
                ensure!(
                    matches!(cfg.source.split('-').next(), Some("en" | "auto"))
                        && cfg.target.split('-').next() == Some("vi"),
                    "OPUS: English → Vietnamese only"
                );
                if self.opus.is_none() {
                    self.opus = Some(opus::Worker::start()?);
                }
                self.opus.as_mut().unwrap().translate(&batch, self.fast)?
            } else if p.id == "google" {
                let lines = protocol::google_batch(&mut self.http, p, cfg, &batch).await?;
                if lines.len() != batch.len() && batch.len() > 1 {
                    // Separators collapsed. Retry smaller groups rather than replaying every row.
                    batch_limit = batch.len().div_ceil(2);
                    continue;
                }
                lines
            } else {
                let system = protocol::prompt(cfg, &recent, Some(&batch));
                let input = serde_json::to_string(&batch)?;
                let request =
                    protocol::generate(&self.http, p, p.model(cfg), &system, &input, None)?;
                let response = self.http.send(p, keys, request).await?;
                let content = protocol::content(p, &response)?;
                protocol::translations(&content, batch.len())?
            };
            ensure!(
                translated.len() == batch.len(),
                "incomplete translation batch"
            );
            let mut invalid = false;
            for ((text, key), line) in pending.iter().zip(translated) {
                if !text::valid(text, &line) {
                    invalid = true;
                    continue;
                }
                let line = line.trim();
                results.insert(*text, line.to_owned());
                self.cache.put(key.clone(), line.to_owned());
                if recent.len() == 4 {
                    recent.remove(0);
                }
                recent.push(text.chars().take(192).collect());
            }
            ensure!(!invalid, "invalid translation or changed game placeholder");
            pending = &pending[batch.len()..];
        }
        self.recent = recent;
        self.history_scope = history_scope;
        Ok(())
    }

    /// Send only the supplied PNG crop to Gemini. Never forward image data to a fallback.
    pub async fn vision(&mut self, cfg: &Config, keys: &Keys, png_base64: &str) -> Result<String> {
        ensure!(!png_base64.trim().is_empty(), "empty image");
        let p = Provider::get("gemini").unwrap();
        self.cache.set_persistent(cfg.persistent_cache).await;
        let scope = cache::scope(p, cfg);
        let key = STANDARD_NO_PAD.encode(
            scope
                .clone()
                .chain_update(b"\0vision\0")
                .chain_update(png_base64)
                .finalize(),
        );
        if let Some(hit) = self.cache.get(&key) {
            return Ok(hit);
        }
        let recent = if self.history_scope == <[u8; 32]>::from(scope.finalize()) {
            &self.recent[..]
        } else {
            &[]
        };
        let system = protocol::prompt(cfg, recent, None);
        let request = protocol::generate(
            &self.http,
            p,
            p.model(cfg),
            &system,
            "Translate this crop.",
            Some(png_base64),
        )?;
        let response = self.http.send(p, keys, request).await?;
        let translation = protocol::content(p, &response)?;
        self.cache.put(key, translation.clone());
        self.cache.flush().await;
        Ok(translation)
    }
}

#[cfg(test)]
mod tests;
