use crate::agy::AgyClient;
use crate::gemini_api;
use crate::state::{AiProvider, ChatSettings, Turn};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ProviderReply {
    pub response: String,
    pub session_id: String,
}

pub fn resolve_cli_by_name(bin_name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    let candidates = [
        format!("{bin_name}.exe"),
        format!("{bin_name}.cmd"),
        format!("{bin_name}.bat"),
        bin_name.to_string(),
    ];
    #[cfg(not(windows))]
    let candidates = [bin_name.to_string()];

    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            for name in &candidates {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }

    if let Some(home) = dirs::home_dir() {
        #[cfg(windows)]
        {
            for name in &candidates {
                for dir in [
                    home.join(".local").join("bin"),
                    dirs::config_dir().unwrap_or_default().join("npm"),
                    dirs::data_local_dir().unwrap_or_default().join("npm"),
                ] {
                    let p = dir.join(name);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            for dir in [
                home.join(".local").join("bin"),
                home.join(".npm-global").join("bin"),
                home.join(".local").join("share").join("pnpm"),
                home.join(".bun").join("bin"),
                PathBuf::from(std::path::MAIN_SEPARATOR_STR)
                    .join("usr")
                    .join("local")
                    .join("bin"),
            ] {
                let p = dir.join(bin_name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn has_openai_key(settings: &ChatSettings) -> Option<String> {
    let k = settings.openai_api_key.trim();
    if !k.is_empty() {
        return Some(k.to_string());
    }
    std::env::var("OPENAI_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn has_claude_key(settings: &ChatSettings) -> Option<String> {
    let k = settings.claude_api_key.trim();
    if !k.is_empty() {
        return Some(k.to_string());
    }
    std::env::var("ANTHROPIC_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn probe_ollama_online(base_url: &str) -> bool {
    let root = base_url.trim().trim_end_matches('/').trim_end_matches("/v1");
    let url = format!("{root}/api/tags");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(200))
        .timeout_read(Duration::from_millis(250))
        .build();
    agent.get(&url).call().is_ok()
}

pub fn resolve_effective_provider(settings: &ChatSettings) -> Option<AiProvider> {
    if settings.provider != AiProvider::Auto {
        return Some(settings.provider.clone());
    }
    // 1. Saved API keys or env vars
    if gemini_api::resolve_api_key(settings).is_some() {
        return Some(AiProvider::GeminiApi);
    }
    if has_openai_key(settings).is_some() {
        return Some(AiProvider::OpenAi);
    }
    if has_claude_key(settings).is_some() {
        return Some(AiProvider::ClaudeApi);
    }
    // 2. Installed local subscription CLIs
    if AgyClient::resolve_executable(&settings.cli_path).is_some() {
        return Some(AiProvider::Agy);
    }
    if resolve_cli_by_name("claude").is_some() {
        return Some(AiProvider::ClaudeCli);
    }
    if resolve_cli_by_name("gemini").is_some() {
        return Some(AiProvider::GeminiCli);
    }
    if resolve_cli_by_name("codex").is_some() {
        return Some(AiProvider::CodexCli);
    }
    // 3. Local Ollama
    if probe_ollama_online(&settings.ollama_base_url) {
        return Some(AiProvider::Ollama);
    }
    None
}

pub fn detect_installed_summary(settings: &ChatSettings) -> Vec<String> {
    let mut list = Vec::new();
    if gemini_api::resolve_api_key(settings).is_some() {
        list.push("Gemini API".to_string());
    }
    if has_openai_key(settings).is_some() {
        list.push("OpenAI API".to_string());
    }
    if has_claude_key(settings).is_some() {
        list.push("Claude API".to_string());
    }
    if AgyClient::resolve_executable(&settings.cli_path).is_some() {
        list.push("agy CLI".to_string());
    }
    if resolve_cli_by_name("claude").is_some() {
        list.push("Claude CLI".to_string());
    }
    if resolve_cli_by_name("gemini").is_some() {
        list.push("Gemini CLI".to_string());
    }
    if resolve_cli_by_name("codex").is_some() {
        list.push("Codex CLI".to_string());
    }
    if probe_ollama_online(&settings.ollama_base_url) {
        list.push("Ollama".to_string());
    }
    list
}

pub fn dispatch_prompt(
    agy: &AgyClient,
    settings: &ChatSettings,
    working_dir: &Path,
    system_instruction: &str,
    full_cli_prompt: &str,
    retry_cli_prompt: &str,
    turns: &[Turn],
    current_user_msg: &str,
    resume_session_id: &str,
) -> Result<ProviderReply, String> {
    let effective = resolve_effective_provider(settings).ok_or_else(|| {
        "Chưa có nguồn AI — gõ `/apikey` để nhập Gemini/OpenAI/Claude key, hoặc cài agy/claude/gemini/codex/ollama."
            .to_string()
    })?;

    match effective {
        AiProvider::GeminiApi => {
            let text = gemini_api::send_prompt(settings, system_instruction, turns, current_user_msg)?;
            Ok(ProviderReply {
                response: text,
                session_id: String::new(),
            })
        }
        AiProvider::OpenAi => {
            let key = has_openai_key(settings).ok_or_else(|| {
                "Chưa có OpenAI API Key — gõ `/apikey` để nhập key (hoặc `/provider auto`).".to_string()
            })?;
            let base = if settings.openai_base_url.trim().is_empty() {
                "https://api.openai.com/v1"
            } else {
                settings.openai_base_url.trim()
            };
            let model = if settings.openai_model.trim().is_empty() {
                "gpt-4o-mini"
            } else {
                settings.openai_model.trim()
            };
            let text = send_openai_compatible(
                base,
                Some(&key),
                model,
                system_instruction,
                turns,
                current_user_msg,
                settings.timeout_seconds,
            )?;
            Ok(ProviderReply {
                response: text,
                session_id: String::new(),
            })
        }
        AiProvider::Ollama => {
            let base = if settings.ollama_base_url.trim().is_empty() {
                "http://127.0.0.1:11434/v1"
            } else {
                settings.ollama_base_url.trim()
            };
            let model = if settings.ollama_model.trim().is_empty() {
                "qwen2.5-coder:7b"
            } else {
                settings.ollama_model.trim()
            };
            let text = send_openai_compatible(
                base,
                None,
                model,
                system_instruction,
                turns,
                current_user_msg,
                settings.timeout_seconds,
            )?;
            Ok(ProviderReply {
                response: text,
                session_id: String::new(),
            })
        }
        AiProvider::ClaudeApi => {
            let key = has_claude_key(settings).ok_or_else(|| {
                "Chưa có Anthropic Claude API Key — gõ `/apikey` để nhập key.".to_string()
            })?;
            let model = if settings.claude_model.trim().is_empty() {
                "claude-sonnet-4-20250514"
            } else {
                settings.claude_model.trim()
            };
            let text = send_claude_api(
                &key,
                model,
                system_instruction,
                turns,
                current_user_msg,
                settings.timeout_seconds,
            )?;
            Ok(ProviderReply {
                response: text,
                session_id: String::new(),
            })
        }
        AiProvider::Agy | AiProvider::Auto => {
            let res = match agy.send_prompt(settings, working_dir, full_cli_prompt, resume_session_id) {
                Ok(r) => r,
                Err(err) if !resume_session_id.is_empty() => agy
                    .send_prompt(settings, working_dir, retry_cli_prompt, "")
                    .map_err(|_| err)?,
                Err(err) => return Err(err),
            };
            Ok(ProviderReply {
                response: res.response,
                session_id: res.session_id,
            })
        }
        AiProvider::ClaudeCli => run_claude_cli(
            working_dir,
            full_cli_prompt,
            retry_cli_prompt,
            resume_session_id,
            &settings.model,
        ),
        AiProvider::GeminiCli => run_gemini_cli(
            working_dir,
            full_cli_prompt,
            retry_cli_prompt,
            resume_session_id,
            &settings.model,
        ),
        AiProvider::CodexCli => run_codex_cli(working_dir, full_cli_prompt),
    }
}

pub fn build_openai_body(
    model: &str,
    system_instruction: &str,
    turns: &[Turn],
    current_user_msg: &str,
) -> Value {
    let mut messages = vec![json!({ "role": "system", "content": system_instruction })];
    for t in turns {
        if !t.prompt.trim().is_empty() {
            messages.push(json!({ "role": "user", "content": t.prompt }));
        }
        if !t.response.trim().is_empty() {
            messages.push(json!({ "role": "assistant", "content": t.response }));
        }
    }
    messages.push(json!({ "role": "user", "content": current_user_msg }));
    json!({
        "model": model,
        "messages": messages,
        "temperature": 0.1
    })
}

pub fn parse_openai_response(val: &Value) -> Result<String, String> {
    if let Some(err) = val.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()) {
        return Err(format!("OpenAI API lỗi: {err}"));
    }
    val.get("choices")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|t| t.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "OpenAI/Ollama API không trả về nội dung.".to_string())
}

fn send_openai_compatible(
    base_url: &str,
    api_key: Option<&str>,
    model: &str,
    system_instruction: &str,
    turns: &[Turn],
    current_user_msg: &str,
    timeout_secs: u64,
) -> Result<String, String> {
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let body = build_openai_body(model, system_instruction, turns, current_user_msg);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(timeout_secs.max(15)))
        .build();
    let mut req = agent.post(&url).set("Content-Type", "application/json");
    if let Some(k) = api_key {
        req = req.set("Authorization", &format!("Bearer {k}"));
    }
    match req.send_json(body) {
        Ok(resp) => {
            let val = resp.into_json::<Value>().map_err(|e| format!("Phản hồi JSON lỗi: {e}"))?;
            parse_openai_response(&val)
        }
        Err(ureq::Error::Status(code, resp)) => {
            let raw = resp.into_string().unwrap_or_default();
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                if let Err(e) = parse_openai_response(&val) {
                    return Err(format!("HTTP {code} — {e}"));
                }
            }
            Err(format!("OpenAI/Ollama API lỗi HTTP {code}."))
        }
        Err(ureq::Error::Transport(t)) => Err(format!("Không kết nối được {url}: {t}")),
    }
}

pub fn build_claude_body(
    model: &str,
    system_instruction: &str,
    turns: &[Turn],
    current_user_msg: &str,
) -> Value {
    let mut messages = Vec::new();
    for t in turns {
        if !t.prompt.trim().is_empty() {
            messages.push(json!({ "role": "user", "content": t.prompt }));
        }
        if !t.response.trim().is_empty() {
            messages.push(json!({ "role": "assistant", "content": t.response }));
        }
    }
    messages.push(json!({ "role": "user", "content": current_user_msg }));
    json!({
        "model": model,
        "max_tokens": 4096,
        "system": system_instruction,
        "messages": messages,
        "temperature": 0.1
    })
}

pub fn parse_claude_response(val: &Value) -> Result<String, String> {
    if let Some(err) = val.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()) {
        return Err(format!("Claude API lỗi: {err}"));
    }
    let mut out = String::new();
    if let Some(arr) = val.get("content").and_then(|c| c.as_array()) {
        for block in arr {
            if let Some(t) = block.get("text").and_then(|x| x.as_str()) {
                out.push_str(t);
            }
        }
    }
    if out.trim().is_empty() {
        Err("Claude API không trả về nội dung.".to_string())
    } else {
        Ok(out)
    }
}

fn send_claude_api(
    api_key: &str,
    model: &str,
    system_instruction: &str,
    turns: &[Turn],
    current_user_msg: &str,
    timeout_secs: u64,
) -> Result<String, String> {
    let body = build_claude_body(model, system_instruction, turns, current_user_msg);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(timeout_secs.max(15)))
        .build();
    match agent
        .post("https://api.anthropic.com/v1/messages")
        .set("Content-Type", "application/json")
        .set("x-api-key", api_key)
        .set("anthropic-version", "2023-06-01")
        .send_json(body)
    {
        Ok(resp) => {
            let val = resp.into_json::<Value>().map_err(|e| format!("Phản hồi JSON lỗi: {e}"))?;
            parse_claude_response(&val)
        }
        Err(ureq::Error::Status(code, resp)) => {
            let raw = resp.into_string().unwrap_or_default();
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                if let Err(e) = parse_claude_response(&val) {
                    return Err(format!("HTTP {code} — {e}"));
                }
            }
            Err(format!("Claude API lỗi HTTP {code}."))
        }
        Err(ureq::Error::Transport(t)) => Err(format!("Không kết nối được Claude API: {t}")),
    }
}

fn build_os_cmd(exe: &Path, args: &[String], working_dir: &Path) -> Command {
    #[cfg(windows)]
    let mut cmd = {
        let lower = exe
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        if lower.ends_with(".cmd") || lower.ends_with(".bat") {
            let mut c = Command::new("cmd.exe");
            c.arg("/c").arg(exe).args(args);
            c
        } else {
            let mut c = Command::new(exe);
            c.args(args);
            c
        }
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new(exe);
        c.args(args);
        c
    };

    let _ = fs::create_dir_all(working_dir);
    cmd.current_dir(working_dir)
        .env("NO_COLOR", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn parse_cli_json(stdout: &str) -> ProviderReply {
    let trimmed = stdout.trim();
    let val = serde_json::from_str::<Value>(trimmed).ok().or_else(|| {
        let start = trimmed.find('{')?;
        let end = trimmed.rfind('}')?;
        if end > start {
            serde_json::from_str::<Value>(&trimmed[start..=end]).ok()
        } else {
            None
        }
    });
    if let Some(Value::Object(map)) = val {
        let response = map
            .get("result")
            .or_else(|| map.get("response"))
            .or_else(|| map.get("text"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let session_id = map
            .get("session_id")
            .or_else(|| map.get("conversation_id"))
            .or_else(|| map.get("sessionId"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        return ProviderReply {
            response,
            session_id,
        };
    }
    ProviderReply {
        response: trimmed.to_string(),
        session_id: String::new(),
    }
}

fn run_claude_cli(
    working_dir: &Path,
    prompt: &str,
    retry_prompt: &str,
    resume_id: &str,
    model: &str,
) -> Result<ProviderReply, String> {
    let exe = resolve_cli_by_name("claude")
        .ok_or_else(|| "Không tìm thấy Claude Code CLI (`claude`).".to_string())?;
    let run_once = |p: &str, r: &str| -> Result<ProviderReply, String> {
        let mut args = vec!["--print".into(), "--output-format".into(), "json".into()];
        if !model.trim().is_empty() {
            args.push("--model".into());
            args.push(model.trim().to_string());
        }
        if !r.trim().is_empty() {
            args.push("--resume".into());
            args.push(r.trim().to_string());
        }
        args.push(p.to_string());
        let output = build_os_cmd(&exe, &args, working_dir)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("Không thể chạy `claude`: {e}"))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Claude CLI lỗi: {}", err.trim()));
        }
        Ok(parse_cli_json(&String::from_utf8_lossy(&output.stdout)))
    };

    match run_once(prompt, resume_id) {
        Ok(ok) => Ok(ok),
        Err(e) if !resume_id.is_empty() => run_once(retry_prompt, "").map_err(|_| e),
        Err(e) => Err(e),
    }
}

fn run_gemini_cli(
    working_dir: &Path,
    prompt: &str,
    retry_prompt: &str,
    resume_id: &str,
    model: &str,
) -> Result<ProviderReply, String> {
    let exe = resolve_cli_by_name("gemini")
        .ok_or_else(|| "Không tìm thấy Gemini CLI (`gemini`).".to_string())?;
    let run_once = |p: &str, r: &str| -> Result<ProviderReply, String> {
        let mut args = vec![
            "-p".into(),
            String::new(),
            "-o".into(),
            "json".into(),
            "--approval-mode".into(),
            "plan".into(),
        ];
        if !model.trim().is_empty() {
            args.push("-m".into());
            args.push(model.trim().to_string());
        }
        if !r.trim().is_empty() {
            args.push("-r".into());
            args.push(r.trim().to_string());
        }
        let mut child = build_os_cmd(&exe, &args, working_dir)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Không thể chạy `gemini`: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(p.as_bytes());
        }
        let output = child
            .wait_with_output()
            .map_err(|e| format!("Lỗi đọc output `gemini`: {e}"))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Gemini CLI lỗi: {}", err.trim()));
        }
        Ok(parse_cli_json(&String::from_utf8_lossy(&output.stdout)))
    };

    match run_once(prompt, resume_id) {
        Ok(ok) => Ok(ok),
        Err(e) if !resume_id.is_empty() => run_once(retry_prompt, "").map_err(|_| e),
        Err(e) => Err(e),
    }
}

fn run_codex_cli(working_dir: &Path, prompt: &str) -> Result<ProviderReply, String> {
    let exe = resolve_cli_by_name("codex")
        .ok_or_else(|| "Không tìm thấy OpenAI Codex CLI (`codex`).".to_string())?;
    let args = vec![
        "exec".into(),
        "--skip-git-repo-check".into(),
        prompt.to_string(),
    ];
    let output = build_os_cmd(&exe, &args, working_dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Không thể chạy `codex`: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Codex CLI lỗi: {}", err.trim()));
    }
    Ok(ProviderReply {
        response: String::from_utf8_lossy(&output.stdout).trim().to_string(),
        session_id: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_openai_and_claude_responses() {
        let oa = json!({
            "choices": [{ "message": { "content": "SELECT 1;" } }]
        });
        assert_eq!(parse_openai_response(&oa).unwrap(), "SELECT 1;");

        let cl = json!({
            "content": [{ "type": "text", "text": "SELECT 2;" }]
        });
        assert_eq!(parse_claude_response(&cl).unwrap(), "SELECT 2;");

        let cl_cli = parse_cli_json(r#"{"result":"SELECT 3;","session_id":"s-9"}"#);
        assert_eq!(cl_cli.response, "SELECT 3;");
        assert_eq!(cl_cli.session_id, "s-9");
    }

    #[test]
    fn auto_detect_prefers_configured_api_key() {
        let mut s = ChatSettings::default();
        s.provider = AiProvider::Auto;
        s.api_key = "AIzaTestKey123456".to_string();
        assert_eq!(resolve_effective_provider(&s), Some(AiProvider::GeminiApi));
    }
}
