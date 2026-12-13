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
    Localize,
    Translate {
        text: String,
    },
    Export,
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
