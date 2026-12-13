use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Signed physical desktop pixels, per monitor v2 process. RGB is 0xRRGGBB.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextBlock {
    pub rect: Rect,
    pub text: String,
    pub fg_color: u32,
    pub bg_color: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub language: String,
    pub theme: String,
    pub material: String,
    pub provider: String,
    pub model: String,
    pub source: String,
    pub target: String,
    pub mode: String,
    pub font: String,
    pub font_size: u32,
    pub opacity: u8,
    pub interval_ms: u64,
    pub debounce_ms: u64,
    pub sensitivity: u32,
    pub vertical: bool,
    pub context: String,
    pub glossary: BTreeMap<String, String>,
    pub fallbacks: Vec<String>,
    pub persistent_cache: bool,
    pub clipboard: bool,
    pub overlay: bool,
    pub regions: Vec<Rect>,
    pub hotkeys: BTreeMap<String, String>,
    pub autostart: bool,
    pub engine: String,
    pub luna_port: u16,
    pub subtitle_seconds: u8,
    pub audio: bool,
    pub presets: BTreeMap<String, Vec<Rect>>,
    pub profiles: BTreeMap<String, serde_json::Value>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            language: "en".into(),
            theme: "dark".into(),
            material: "fluent".into(),
            provider: "google".into(),
            model: String::new(),
            source: "auto".into(),
            target: "vi".into(),
            mode: "inplace".into(),
            font: "Segoe UI".into(),
            font_size: 28,
            opacity: 100,
            interval_ms: 350,
            debounce_ms: 180,
            sensitivity: 3,
            vertical: false,
            context: String::new(),
            glossary: BTreeMap::new(),
            fallbacks: vec![],
            persistent_cache: false,
            clipboard: false,
            overlay: true,
            regions: vec![],
            autostart: false,
            engine: "windows".into(),
            luna_port: 2333,
            subtitle_seconds: 5,
            audio: false,
            presets: BTreeMap::new(),
            profiles: BTreeMap::new(),
            hotkeys: [
                ("hub", "Ctrl+Alt+T"),
                ("toggle", "Alt+G"),
                ("select", "Alt+Q"),
                ("overlay", "Alt+F"),
                ("history", "Alt+C"),
            ]
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
        }
    }
}
pub type Keys = BTreeMap<String, Vec<String>>;
mod config;
pub mod i18n;
pub mod ipc;
