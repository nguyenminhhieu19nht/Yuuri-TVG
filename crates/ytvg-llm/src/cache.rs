use crate::provider::Provider;
use lru::LruCache;
use sha2::{Digest, Sha256};
use std::{
    num::NonZeroUsize,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use tokio::fs;
use ytvg_core::Config;

const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_ENTRY: usize = 64 * 1024;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

pub(crate) fn scope(p: &Provider, cfg: &Config) -> Sha256 {
    let settings = serde_json::json!([
        "templates-v1",
        p.id,
        p.model(cfg),
        cfg.source,
        cfg.target,
        cfg.context,
        cfg.glossary
    ]);
    Sha256::new().chain_update(settings.to_string())
}

pub(crate) struct Cache {
    file: PathBuf,
    entries: LruCache<String, String>,
    persistent: bool,
    dirty: bool,
}

impl Cache {
    pub fn new(dir: &Path) -> Self {
        Self {
            file: dir.join("translations.json"),
            entries: LruCache::new(NonZeroUsize::new(2048).unwrap()),
            persistent: false,
            dirty: false,
        }
    }

    pub async fn set_persistent(&mut self, enabled: bool) {
        if self.persistent == enabled {
            return;
        }
        // Never flush translations obtained before the user opted in.
        self.entries.clear();
        self.persistent = enabled;
        self.dirty = false;
        if enabled
            && let Ok(metadata) = fs::metadata(&self.file).await
            && metadata.len() <= MAX_FILE
            && let Ok(data) = fs::read(&self.file).await
            && let Ok(entries) = serde_json::from_slice::<Vec<serde_json::Value>>(&data)
        {
            for entry in entries {
                if let Ok((key, text)) = serde_json::from_value::<(String, String)>(entry)
                    && key.len() == 43
                    && text.len() <= MAX_ENTRY
                    && !text.trim().is_empty()
                    && !text.contains(['\0', '\u{fffd}'])
                {
                    self.entries.put(key, text);
                }
            }
        }
    }

    pub fn get(&mut self, key: &str) -> Option<String> {
        self.entries.get(key).cloned()
    }

    pub fn put(&mut self, key: String, text: String) {
        if text.len() > MAX_ENTRY {
            return;
        }
        self.entries.put(key, text);
        self.dirty = true;
    }

    // The cache is best effort. An unwritable directory must not discard a paid translation.
    pub async fn flush(&mut self) {
        if !self.persistent || !self.dirty {
            return;
        }
        let mut budget = MAX_FILE as usize;
        let mut entries: Vec<_> = self
            .entries
            .iter()
            .take_while(|(key, text)| {
                // JSON escaping can expand each byte up to sixfold.
                budget = budget.saturating_sub(key.len() + text.len() * 6 + 10);
                budget > 0
            })
            .collect();
        entries.reverse();
        let Ok(data) = serde_json::to_vec(&entries) else {
            return;
        };
        // The settings test, a localization job and an OCR session can own separate routers.
        let tmp = self.file.with_extension(format!(
            "{}.{}.tmp",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        if let Some(dir) = self.file.parent()
            && fs::create_dir_all(dir).await.is_ok()
            && fs::write(&tmp, data).await.is_ok()
            && fs::rename(&tmp, &self.file).await.is_ok()
        {
            self.dirty = false;
        } else {
            let _ = fs::remove_file(tmp).await;
        }
    }
}
