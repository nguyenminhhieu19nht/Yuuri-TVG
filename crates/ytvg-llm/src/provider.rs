use serde_json::{Value, json};
use ytvg_core::Config;

pub(crate) struct Provider {
    pub id: &'static str,
    name: &'static str,
    models: &'static [&'static str],
    pub url: &'static str,
}

impl Provider {
    pub fn get(id: &str) -> Option<&'static Self> {
        PROVIDERS.iter().find(|p| p.id == id)
    }

    pub fn model<'a>(&self, cfg: &'a Config) -> &'a str {
        if cfg.provider == self.id && !cfg.model.trim().is_empty() {
            cfg.model.trim()
        } else {
            self.models[0]
        }
    }

    pub fn local(&self) -> bool {
        matches!(self.id, "ollama" | "lmstudio")
    }
}

const PROVIDERS: &[Provider] = &[
    Provider {
        id: "opus",
        name: "OPUS · EN → VI",
        models: &["opus-en-vi"],
        url: "",
    },
    Provider {
        id: "google",
        name: "Google Translate (unofficial, no key)",
        models: &["gtx"],
        url: "https://translate.googleapis.com/translate_a/single",
    },
    Provider {
        id: "glm",
        name: "GLM (Z.ai)",
        models: &["glm-5.3-flash", "glm-5.4"],
        url: "https://api.z.ai/api/paas/v4/chat/completions",
    },
    Provider {
        id: "groq",
        name: "Groq",
        models: &[
            "llama-3.1-8b-instant",
            "llama-3.3-70b-versatile",
            "openai/gpt-oss-20b",
        ],
        url: "https://api.groq.com/openai/v1/chat/completions",
    },
    Provider {
        id: "openrouter",
        name: "OpenRouter",
        models: &[
            "openai/gpt-4.1-mini",
            "google/gemini-3.1-flash-lite",
            "openrouter/free",
        ],
        url: "https://openrouter.ai/api/v1/chat/completions",
    },
    Provider {
        id: "deepseek",
        name: "DeepSeek",
        models: &["deepseek-flash", "deepseek-v4-pro"],
        url: "https://api.deepseek.com/chat/completions",
    },
    Provider {
        id: "qwen",
        name: "Qwen (DashScope International)",
        models: &["qwen-flash", "qwen-plus", "qwen-max"],
        url: "https://dashscope-intl.aliyuncs.com/compatible-mode/v1/chat/completions",
    },
    Provider {
        id: "openai",
        name: "OpenAI",
        models: &["gpt-4.1-mini", "gpt-4.1-nano", "gpt-5-mini"],
        url: "https://api.openai.com/v1/chat/completions",
    },
    Provider {
        id: "ollama",
        name: "Ollama",
        models: &["qwen2.5:7b", "gemma3:4b", "llama3.2"],
        url: "http://127.0.0.1:11434/v1/chat/completions",
    },
    Provider {
        id: "lmstudio",
        name: "LM Studio",
        models: &["local-model", "qwen2.5-7b-instruct"],
        url: "http://127.0.0.1:1234/v1/chat/completions",
    },
    Provider {
        id: "gemini",
        name: "Google Gemini",
        models: &["gemini-3.1-flash-lite", "gemini-3.6-flash"],
        url: "https://generativelanguage.googleapis.com/v1beta/models",
    },
    Provider {
        id: "claude",
        name: "Claude (Anthropic)",
        models: &["claude-haiku-4-5", "claude-sonnet-4-6"],
        url: "https://api.anthropic.com/v1/messages",
    },
];

/// Provider IDs are also the lookup keys in `ytvg_core::Keys`.
pub fn providers() -> Value {
    Value::Array(
        PROVIDERS
            .iter()
            .map(|p| json!({"id":p.id, "name":p.name, "models":p.models}))
            .collect(),
    )
}
