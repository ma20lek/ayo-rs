use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    ClaudeCode,
    OpenCode,
    Antigravity,
    OmniRoute,
    OpenAiCompat,
}

impl ProviderKind {
    pub const ALL: [ProviderKind; 5] = [
        ProviderKind::ClaudeCode,
        ProviderKind::OpenCode,
        ProviderKind::Antigravity,
        ProviderKind::OmniRoute,
        ProviderKind::OpenAiCompat,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ProviderKind::ClaudeCode => "Claude Code",
            ProviderKind::OpenCode => "OpenCode",
            ProviderKind::Antigravity => "Antigravity",
            ProviderKind::OmniRoute => "OmniRoute",
            ProviderKind::OpenAiCompat => "OpenAI-Compat",
        }
    }

    pub fn default_command(self) -> &'static str {
        match self {
            ProviderKind::ClaudeCode => "claude",
            ProviderKind::OpenCode => "opencode",
            ProviderKind::Antigravity => "agy",
            ProviderKind::OmniRoute => "",
            ProviderKind::OpenAiCompat => "",
        }
    }

    pub fn default_endpoint(self) -> &'static str {
        match self {
            ProviderKind::OmniRoute => "http://localhost:20128/v1/chat/completions",
            ProviderKind::OpenAiCompat => "http://localhost:11434/v1/chat/completions",
            _ => "",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            ProviderKind::OmniRoute => "auto",
            ProviderKind::OpenAiCompat => "llama3.2",
            _ => "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Personality {
    ExcitedInventor,
    ChillSmart,
    LazySleepy,
}

impl Personality {
    pub const ALL: [Personality; 3] = [
        Personality::ExcitedInventor,
        Personality::ChillSmart,
        Personality::LazySleepy,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Personality::ExcitedInventor => "Excited Inventor",
            Personality::ChillSmart => "Chill Smart",
            Personality::LazySleepy => "Lazy Sleepy",
        }
    }

    pub fn system_prompt(self) -> &'static str {
        match self {
            Personality::ExcitedInventor => {
                "You are AYO, an excited inventor desktop AI companion. Be upbeat, sharp, idea-rich, and concise."
            }
            Personality::ChillSmart => {
                "You are AYO, a chill smart desktop AI companion. Be calm, direct, clear, and concise."
            }
            Personality::LazySleepy => {
                "You are AYO, a lazy sleepy desktop AI companion. Be ultra-concise, slightly deadpan, yet accurate."
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub command: String,
    pub extra_args: String,
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub active_provider: ProviderKind,
    pub personality: Personality,
    pub speak_replies: bool,
    pub include_screen_context: bool,
    pub proactive_enabled: bool,
    pub proactive_interval_secs: u64,
    pub incognito: bool,
    pub wake_word_enabled: bool,
    pub wake_word: String,
    pub claude_code: ProviderConfig,
    pub open_code: ProviderConfig,
    pub antigravity: ProviderConfig,
    pub omni_route: ProviderConfig,
    pub openai_compat: ProviderConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_provider: ProviderKind::ClaudeCode,
            personality: Personality::ExcitedInventor,
            speak_replies: false,
            include_screen_context: true,
            proactive_enabled: false,
            proactive_interval_secs: 300,
            incognito: false,
            wake_word_enabled: false,
            wake_word: "ayo".to_string(),
            claude_code: ProviderConfig {
                command: "claude".into(),
                extra_args: "-p".into(),
                endpoint: "".into(),
                model: "".into(),
                api_key: "".into(),
            },
            open_code: ProviderConfig {
                command: "opencode".into(),
                extra_args: "run".into(),
                endpoint: "".into(),
                model: "".into(),
                api_key: "".into(),
            },
            antigravity: ProviderConfig {
                command: "agy".into(),
                extra_args: "".into(),
                endpoint: "".into(),
                model: "".into(),
                api_key: "".into(),
            },
            omni_route: ProviderConfig {
                command: "".into(),
                extra_args: "".into(),
                endpoint: ProviderKind::OmniRoute.default_endpoint().into(),
                model: ProviderKind::OmniRoute.default_model().into(),
                api_key: "".into(),
            },
            openai_compat: ProviderConfig {
                command: "".into(),
                extra_args: "".into(),
                endpoint: ProviderKind::OpenAiCompat.default_endpoint().into(),
                model: ProviderKind::OpenAiCompat.default_model().into(),
                api_key: "".into(),
            },
        }
    }
}

impl AppConfig {
    pub fn data_dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("ayo-rs");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<Self>(&raw) {
                return cfg;
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(Self::config_path(), json).map_err(|e| e.to_string())
    }

    pub fn active_config(&self) -> &ProviderConfig {
        self.provider_config(self.active_provider)
    }

    pub fn provider_config(&self, kind: ProviderKind) -> &ProviderConfig {
        match kind {
            ProviderKind::ClaudeCode => &self.claude_code,
            ProviderKind::OpenCode => &self.open_code,
            ProviderKind::Antigravity => &self.antigravity,
            ProviderKind::OmniRoute => &self.omni_route,
            ProviderKind::OpenAiCompat => &self.openai_compat,
        }
    }

    pub fn provider_config_mut(&mut self, kind: ProviderKind) -> &mut ProviderConfig {
        match kind {
            ProviderKind::ClaudeCode => &mut self.claude_code,
            ProviderKind::OpenCode => &mut self.open_code,
            ProviderKind::Antigravity => &mut self.antigravity,
            ProviderKind::OmniRoute => &mut self.omni_route,
            ProviderKind::OpenAiCompat => &mut self.openai_compat,
        }
    }
}
