use crate::Config;
use anyhow::{Context, Result};
use serde_json::Value;
impl Config {
    pub fn normalize(&mut self) {
        self.interval_ms = self.interval_ms.clamp(80, 10000);
        self.debounce_ms = self.debounce_ms.min(5000);
        self.sensitivity = self.sensitivity.min(64);
        self.font_size = self.font_size.clamp(8, 150);
        self.opacity = self.opacity.min(100);
        self.subtitle_seconds = self.subtitle_seconds.clamp(1, 30);
        self.luna_port = self.luna_port.max(1);
        if !matches!(
            self.engine.as_str(),
            "windows" | "vision" | "luna" | "stream"
        ) {
            self.engine = "windows".into();
        }
        self.regions.retain(|r| {
            r.w > 0
                && r.h > 0
                && r.w <= 16384
                && r.h <= 16384
                && r.x.unsigned_abs() < 100000
                && r.y.unsigned_abs() < 100000
        });
        self.regions.truncate(5);
        if !matches!(self.language.as_str(), "vi" | "zh-CN" | "en") {
            self.language = "en".into();
        }
    }
    pub fn patched(&self, patch: &Value) -> Result<Self> {
        let mut value = serde_json::to_value(self)?;
        for (k, v) in patch.as_object().context("Invalid settings")? {
            if value.get(k).is_some() {
                value[k] = v.clone();
            }
        }
        let mut cfg: Self = serde_json::from_value(value)?;
        cfg.normalize();
        Ok(cfg)
    }
}
