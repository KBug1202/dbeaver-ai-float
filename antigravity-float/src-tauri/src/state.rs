use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_PROMPT_HISTORY: usize = 100;
pub const MAX_RECENT_TURNS: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum InsertMode {
    Append,
    Replace,
}

impl Default for InsertMode {
    fn default() -> Self {
        InsertMode::Append
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum DeliveryMode {
    Guided,
    AutoType,
}

impl Default for DeliveryMode {
    fn default() -> Self {
        DeliveryMode::Guided
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum OutputRoute {
    Auto,
    DBeaver,
    Inline,
}

impl Default for OutputRoute {
    fn default() -> Self {
        OutputRoute::Auto
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum AiProvider {
    Auto,
    #[serde(alias = "GEMINIAPI")]
    GeminiApi,
    #[serde(alias = "OPENAI")]
    OpenAi,
    #[serde(alias = "CLAUDEAPI")]
    ClaudeApi,
    #[serde(alias = "OLLAMA")]
    Ollama,
    #[serde(alias = "AGY")]
    Agy,
    #[serde(alias = "CLAUDECLI")]
    ClaudeCli,
    #[serde(alias = "GEMINICLI")]
    GeminiCli,
    #[serde(alias = "CODEXCLI")]
    CodexCli,
}

impl Default for AiProvider {
    fn default() -> Self {
        AiProvider::Auto
    }
}

impl AiProvider {
    pub fn display_name(&self) -> &'static str {
        match self {
            AiProvider::Auto => "Auto",
            AiProvider::GeminiApi => "Gemini API",
            AiProvider::OpenAi => "OpenAI",
            AiProvider::ClaudeApi => "Claude API",
            AiProvider::Ollama => "Ollama",
            AiProvider::Agy => "agy CLI",
            AiProvider::ClaudeCli => "Claude CLI",
            AiProvider::GeminiCli => "Gemini CLI",
            AiProvider::CodexCli => "Codex CLI",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSettings {
    #[serde(default)]
    pub cli_path: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u64,
    #[serde(default)]
    pub insert_mode: InsertMode,
    #[serde(default)]
    pub delivery_mode: DeliveryMode,
    #[serde(default = "default_typing_delay")]
    pub typing_delay_ms: u64,
    #[serde(default)]
    pub output_route: OutputRoute,
    #[serde(default)]
    pub provider: AiProvider,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_gemini_model")]
    pub gemini_model: String,
    #[serde(default)]
    pub openai_api_key: String,
    #[serde(default = "default_openai_base_url")]
    pub openai_base_url: String,
    #[serde(default = "default_openai_model")]
    pub openai_model: String,
    #[serde(default)]
    pub claude_api_key: String,
    #[serde(default = "default_claude_model")]
    pub claude_model: String,
    #[serde(default = "default_ollama_base_url")]
    pub ollama_base_url: String,
    #[serde(default = "default_ollama_model")]
    pub ollama_model: String,
    #[serde(default)]
    pub theme: ThemeConfig,
    #[serde(default = "default_true")]
    pub content_protected: bool,
}

fn default_true() -> bool {
    true
}

fn default_openai_base_url() -> String {
    "https://api.openai.com/v1".to_string()
}

fn default_openai_model() -> String {
    "gpt-4o-mini".to_string()
}

fn default_claude_model() -> String {
    "claude-sonnet-4-20250514".to_string()
}

fn default_ollama_base_url() -> String {
    "http://127.0.0.1:11434/v1".to_string()
}

fn default_ollama_model() -> String {
    "qwen2.5-coder:7b".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemePalette {
    pub source: String,
    pub is_dark: bool,
    pub bg: String,
    pub surface: String,
    pub border: String,
    pub border_focus: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub ok: String,
    pub radius_px: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeConfig {
    #[serde(default = "default_theme_preset")]
    pub preset: String,
    #[serde(default)]
    pub bg_override: Option<String>,
    #[serde(default)]
    pub border_override: Option<String>,
    #[serde(default)]
    pub radius_override: Option<u32>,
}

fn default_theme_preset() -> String {
    "auto".to_string()
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            preset: default_theme_preset(),
            bg_override: None,
            border_override: None,
            radius_override: None,
        }
    }
}

fn default_timeout() -> u64 {
    120
}

fn default_typing_delay() -> u64 {
    68
}

fn default_gemini_model() -> String {
    "gemini-2.5-flash".to_string()
}

pub fn mask_api_key(key: &str) -> String {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "****".to_string();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}...{suffix}")
}

impl Default for ChatSettings {
    fn default() -> Self {
        Self {
            cli_path: String::new(),
            model: String::new(),
            timeout_seconds: 120,
            insert_mode: InsertMode::Append,
            delivery_mode: DeliveryMode::Guided,
            typing_delay_ms: 68,
            output_route: OutputRoute::Auto,
            provider: AiProvider::Auto,
            api_key: String::new(),
            gemini_model: default_gemini_model(),
            openai_api_key: String::new(),
            openai_base_url: default_openai_base_url(),
            openai_model: default_openai_model(),
            claude_api_key: String::new(),
            claude_model: default_claude_model(),
            ollama_base_url: default_ollama_base_url(),
            ollama_model: default_ollama_model(),
            theme: ThemeConfig::default(),
            content_protected: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    pub prompt: String,
    pub response: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionState {
    #[serde(default = "default_conn_id")]
    pub connection_id: String,
    #[serde(default = "default_conn_name")]
    pub connection_name: String,
    #[serde(default = "default_dialect")]
    pub dialect_name: String,
    #[serde(default)]
    pub gemini_session_id: String,
    #[serde(default)]
    pub schema_digest: String,
    #[serde(default)]
    pub selected_tables: Vec<String>,
    #[serde(default)]
    pub prompt_history: Vec<String>,
    #[serde(default)]
    pub recent_turns: Vec<Turn>,
}

fn default_conn_id() -> String {
    "default".to_string()
}

fn default_conn_name() -> String {
    "Default".to_string()
}

fn default_dialect() -> String {
    "SQL".to_string()
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            connection_id: default_conn_id(),
            connection_name: default_conn_name(),
            dialect_name: default_dialect(),
            gemini_session_id: String::new(),
            schema_digest: String::new(),
            selected_tables: Vec::new(),
            prompt_history: Vec::new(),
            recent_turns: Vec::new(),
        }
    }
}

impl SessionState {
    pub fn add_prompt_history(&mut self, prompt: &str) {
        let trimmed = prompt.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.prompt_history.last().map(|s| s.as_str()) == Some(trimmed) {
            return;
        }
        self.prompt_history.push(trimmed.to_string());
        while self.prompt_history.len() > MAX_PROMPT_HISTORY {
            self.prompt_history.remove(0);
        }
    }

    pub fn add_turn(&mut self, prompt: &str, response: &str) {
        self.recent_turns.push(Turn {
            prompt: prompt.to_string(),
            response: response.to_string(),
        });
        while self.recent_turns.len() > MAX_RECENT_TURNS {
            self.recent_turns.remove(0);
        }
    }

    pub fn reset_session(&mut self) {
        self.gemini_session_id.clear();
        self.schema_digest.clear();
        self.recent_turns.clear();
    }
}

/// Shared cross-platform data directory (matches DBeaver Bridge `Activator.getDataDir()`).
pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(dir) = dirs::data_local_dir().or_else(dirs::config_dir) {
            return dir.join("dbeaver-gemini-chat");
        }
        return dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".dbeaver-gemini-chat");
    }
    #[cfg(not(windows))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("dbeaver-gemini-chat");
            }
        }
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".config")
            .join("dbeaver-gemini-chat")
    }
}

pub fn sanitize_key(connection_id: &str) -> String {
    let trimmed = connection_id.trim();
    if trimmed.is_empty() {
        return "default".to_string();
    }
    let cleaned: String = trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.len() > 48 {
        let mut hasher = Sha256::new();
        hasher.update(trimmed.as_bytes());
        let hash = hasher.finalize();
        let short: String = hash.iter().take(6).map(|b| format!("{:02x}", b)).collect();
        format!("{}_{}", &cleaned[..32], short)
    } else {
        cleaned
    }
}

pub fn load_settings(base: &Path) -> ChatSettings {
    let file = base.join("settings.json");
    if let Ok(raw) = fs::read_to_string(&file) {
        if let Ok(parsed) = serde_json::from_str::<ChatSettings>(&raw) {
            return parsed;
        }
    }
    ChatSettings::default()
}

pub fn save_settings(base: &Path, settings: &ChatSettings) -> Result<(), String> {
    fs::create_dir_all(base).map_err(|e| format!("Cannot create config dir: {}", e))?;
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(base.join("settings.json"), json).map_err(|e| e.to_string())
}

pub fn load_session(
    base: &Path,
    connection_id: &str,
    connection_name: &str,
    dialect_name: &str,
) -> SessionState {
    let file = base
        .join("sessions")
        .join(format!("{}.json", sanitize_key(connection_id)));
    let mut state = fs::read_to_string(&file)
        .ok()
        .and_then(|raw| serde_json::from_str::<SessionState>(&raw).ok())
        .unwrap_or_default();

    state.connection_id = connection_id.to_string();
    if !connection_name.trim().is_empty() {
        state.connection_name = connection_name.to_string();
    }
    if !dialect_name.trim().is_empty() {
        state.dialect_name = dialect_name.to_string();
    }
    state
}

pub fn save_session(base: &Path, state: &SessionState) -> Result<(), String> {
    let dir = base.join("sessions");
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create sessions dir: {}", e))?;
    let file = dir.join(format!("{}.json", sanitize_key(&state.connection_id)));
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(file, json).map_err(|e| e.to_string())
}
