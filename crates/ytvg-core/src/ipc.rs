use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize)]
pub struct Entry {
    pub source: String,
    pub target: String,
}
#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    Ready,
    SmokePassed,
    Demo,
    Save {
        patch: serde_json::Value,
    },
    Keys {
        provider: String,
        keys: Vec<String>,
    },
    Test,
    Toggle,
    LaunchLuna,
    Localize {
        #[serde(default = "default_folder_mode")]
        mode: String,
    },
    LocalizeFolder {
        #[serde(default = "default_folder_mode")]
        mode: String,
    },
    ApplyPatch,
    BuildPatch {
        ids: Vec<usize>,
    },
    RestorePatch,
    Translate {
        text: String,
    },
    Export,
    FilmBatch {
        session: u64,
        batch: u64,
        lines: Vec<String>,
    },
    FilmStop,
    FilmCrop {
        id: u64,
        width: i32,
        height: i32,
        pixels: String,
    },
    FilmExport {
        srt: String,
    },
    CancelJob,
    Select {
        #[serde(default)]
        add: bool,
    },
    Desktop,
    Windows,
    Window {
        id: isize,
    },
    Shortcut,
    Hide,
    Quit,
    History,
    ClearHistory,
}

fn default_folder_mode() -> String {
    "auto".into()
}
