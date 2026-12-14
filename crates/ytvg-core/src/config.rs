use crate::Config;
use anyhow::{Context, Result};
use serde_json::Value;
impl Config {
    pub fn normalize(&mut self) {
        self.interval_ms = self.interval_ms.clamp(80, 10000);
        self.live_interval = self.live_interval.clamp(40, 1000);
        self.live_band = self.live_band.clamp(10, 60);
        if !matches!(self.live_filter.as_str(), "normal" | "white" | "yellow") {
            self.live_filter = "normal".into();
        }
        self.debounce_ms = self.debounce_ms.min(5000);
        self.sensitivity = self.sensitivity.min(64);
        self.font_size = self.font_size.clamp(8, 150);
        if !matches!(self.font_weight, 400 | 500 | 600 | 700) {
            self.font_weight = 600;
        }
        self.opacity = self.opacity.min(100);
        self.outline_width = self.outline_width.clamp(1, 4);
        self.subtitle_background_opacity = self.subtitle_background_opacity.min(100);
        self.subtitle_width = self.subtitle_width.clamp(40, 100);
        self.subtitle_margin_bottom = self.subtitle_margin_bottom.min(30);
        self.subtitle_seconds = self.subtitle_seconds.clamp(1, 30);
        if !matches!(
            self.inplace_color_mode.as_str(),
            "auto" | "light" | "dark" | "custom"
        ) {
            self.inplace_color_mode = "auto".into();
        }
        if !matches!(
            self.inplace_background_mode.as_str(),
            "sample" | "solid" | "transparent"
        ) {
            self.inplace_background_mode = "sample".into();
        }
        if !matches!(self.inplace_align.as_str(), "left" | "center" | "right") {
            self.inplace_align = "center".into();
        }
        self.inplace_background_opacity = self.inplace_background_opacity.min(100);
        if !matches!(self.subtitle_align.as_str(), "left" | "center" | "right") {
            self.subtitle_align = "center".into();
        }
        if !matches!(
            self.localize_mode.as_str(),
            "auto" | "rpg" | "subtitles" | "tables" | "text" | "dictionary"
        ) {
            self.localize_mode = "auto".into();
        }
        self.luna_port = self.luna_port.max(1);
        if !matches!(
            self.engine.as_str(),
            "windows" | "vision" | "luna" | "stream" | "live"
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
