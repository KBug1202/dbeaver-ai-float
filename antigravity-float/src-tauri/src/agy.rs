use crate::state::ChatSettings;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct AgyResult {
    pub response: String,
    pub session_id: String,
    pub error: String,
}

impl AgyResult {
    pub fn has_error(&self) -> bool {
        !self.error.trim().is_empty()
    }
}

#[derive(Clone, Default)]
pub struct AgyClient {
    active_pid: Arc<Mutex<Option<u32>>>,
}

impl AgyClient {
    pub fn cancel_active(&self) {
        let pid = self.active_pid.lock().ok().and_then(|mut g| g.take());
        if let Some(pid) = pid {
            kill_pid(pid);
        }
    }

    pub fn resolve_executable(configured_path: &str) -> Option<PathBuf> {
        let trimmed = configured_path.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Some(p);
            }
        }

        #[cfg(windows)]
        let names = ["agy.exe", "agy.cmd", "agy.bat", "agy"];
        #[cfg(not(windows))]
        let names = ["agy"];

        if let Ok(path_env) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_env) {
                for name in &names {
                    let cand = dir.join(name);
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }

        let mut fallbacks: Vec<PathBuf> = Vec::new();
        if let Some(home) = dirs::home_dir() {
            #[cfg(windows)]
            {
                fallbacks.push(home.join(".gemini").join("antigravity-cli").join("bin").join("agy.exe"));
                fallbacks.push(home.join(".local").join("bin").join("agy.exe"));
                if let Some(local) = dirs::data_local_dir() {
                    fallbacks.push(local.join("antigravity-cli").join("agy.exe"));
                }
                if let Some(roaming) = dirs::config_dir() {
                    fallbacks.push(roaming.join("npm").join("agy.cmd"));
                }
            }
            #[cfg(not(windows))]
            {
                fallbacks.push(home.join(".local").join("bin").join("agy"));
                fallbacks.push(home.join(".gemini").join("antigravity-cli").join("bin").join("agy"));
                fallbacks.push(PathBuf::from(std::path::MAIN_SEPARATOR_STR).join("usr").join("local").join("bin").join("agy"));
            }
        }

        fallbacks.into_iter().find(|p| p.is_file())
    }

    pub fn send_prompt(
        &self,
        settings: &ChatSettings,
        working_dir: &Path,
        prompt_text: &str,
        resume_session_id: &str,
    ) -> Result<AgyResult, String> {
        let cli = Self::resolve_executable(&settings.cli_path).ok_or_else(|| {
            "Không tìm thấy Antigravity CLI (`agy`). Kiểm tra PATH hoặc đường dẫn trong Cài đặt."
                .to_string()
        })?;

        fs::create_dir_all(working_dir)
            .map_err(|e| format!("Không thể tạo thư mục phiên làm việc: {e}"))?;

        let mut args: Vec<String> = vec![
            "--output-format".into(),
            "json".into(),
            "--disable-slash-commands".into(),
        ];
        if !settings.model.trim().is_empty() {
            args.push("--model".into());
            args.push(settings.model.trim().to_string());
        }
        if !resume_session_id.trim().is_empty() {
            args.push("--resume".into());
            args.push(resume_session_id.trim().to_string());
        }
        args.push("--print".into());
        args.push(prompt_text.to_string());

        let (exit_code, stdout, stderr) =
            self.run_command(&cli, &args, working_dir, settings.timeout_seconds)?;

        let parsed = parse_json_output(&stdout);
        if parsed.has_error() {
            return Err(format!("Antigravity CLI lỗi: {}", truncate(&parsed.error, 240)));
        }
        if exit_code != 0 {
            let combined = format!("{stderr}\n{stdout}").trim().to_string();
            let lower = combined.to_lowercase();
            if lower.contains("login")
                || lower.contains("auth")
                || lower.contains("unauthorized")
                || lower.contains("sign in")
            {
                return Err(
                    "Antigravity CLI chưa đăng nhập — hãy mở `agy` trong terminal để đăng nhập."
                        .to_string(),
                );
            }
            let detail = if combined.is_empty() {
                format!("Exit code {exit_code}")
            } else {
                truncate(&combined, 240)
            };
            return Err(format!("Antigravity CLI lỗi: {detail}"));
        }

        Ok(parsed)
    }

    pub fn check_health(&self, cli_path: &str) -> String {
        let Some(cli) = Self::resolve_executable(cli_path) else {
            return "Không tìm thấy Antigravity CLI (`agy`).".to_string();
        };
        let work_dir = cli.parent().unwrap_or_else(|| Path::new("."));
        match self.run_command(&cli, &["--version".to_string()], work_dir, 15) {
            Ok((0, stdout, _)) => format!("OK: {} (v{})", cli.display(), stdout.trim()),
            Ok((code, stdout, stderr)) => {
                format!("Lỗi CLI (exit {code}): {}", truncate(&format!("{stderr} {stdout}"), 180))
            }
            Err(e) => format!("Lỗi kiểm tra CLI: {e}"),
        }
    }

    fn run_command(
        &self,
        cli: &Path,
        args: &[String],
        working_dir: &Path,
        timeout_secs: u64,
    ) -> Result<(i32, String, String), String> {
        let mut cmd = build_command(cli, args);
        cmd.current_dir(working_dir)
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Không thể chạy Antigravity CLI: {e}"))?;
        let pid = child.id();
        if let Ok(mut guard) = self.active_pid.lock() {
            *guard = Some(pid);
        }

        let start = Instant::now();
        let timeout = Duration::from_secs(timeout_secs.max(15));
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if start.elapsed() >= timeout {
                        let _ = child.kill();
                        let _ = child.wait();
                        self.clear_pid(pid);
                        return Err(format!("Hết thời gian chờ Antigravity CLI ({timeout_secs}s)."));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => {
                    self.clear_pid(pid);
                    return Err(format!("Lỗi chờ tiến trình agy: {e}"));
                }
            }
        }

        let output = child
            .wait_with_output()
            .map_err(|e| format!("Lỗi đọc output từ agy: {e}"))?;
        self.clear_pid(pid);

        let exit_code = output.status.code().unwrap_or(-1);
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        Ok((exit_code, stdout, stderr))
    }

    fn clear_pid(&self, pid: u32) {
        if let Ok(mut guard) = self.active_pid.lock() {
            if *guard == Some(pid) {
                *guard = None;
            }
        }
    }
}

fn build_command(cli: &Path, args: &[String]) -> Command {
    #[cfg(windows)]
    {
        let lower = cli
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        if lower.ends_with(".cmd") || lower.ends_with(".bat") {
            let mut cmd = Command::new("cmd.exe");
            cmd.arg("/c").arg(cli);
            cmd.args(args);
            return cmd;
        }
    }
    let mut cmd = Command::new(cli);
    cmd.args(args);
    cmd
}

fn kill_pid(pid: u32) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/F", "/T"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-9", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

pub fn parse_json_output(stdout: &str) -> AgyResult {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return AgyResult {
            response: String::new(),
            session_id: String::new(),
            error: String::new(),
        };
    }

    let parsed_val: Option<Value> = serde_json::from_str::<Value>(trimmed).ok().or_else(|| {
        let start = trimmed.find('{')?;
        let end = trimmed.rfind('}')?;
        if end > start {
            serde_json::from_str::<Value>(&trimmed[start..=end]).ok()
        } else {
            None
        }
    });

    if let Some(Value::Object(map)) = parsed_val {
        let status = map
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut error = map
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let response = map
            .get("response")
            .or_else(|| map.get("text"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let session_id = map
            .get("conversation_id")
            .or_else(|| map.get("session_id"))
            .or_else(|| map.get("sessionId"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        if status.eq_ignore_ascii_case("ERROR") && error.is_empty() {
            error = if response.is_empty() {
                "Unknown CLI error".to_string()
            } else {
                response.clone()
            };
        }
        return AgyResult {
            response,
            session_id,
            error,
        };
    }

    AgyResult {
        response: trimmed.to_string(),
        session_id: String::new(),
        error: String::new(),
    }
}

fn truncate(s: &str, max: usize) -> String {
    let single: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if single.chars().count() <= max {
        single
    } else {
        let mut out: String = single.chars().take(max).collect();
        out.push_str("...");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agy_success_and_error_json() {
        let ok = parse_json_output(
            r#"{"conversation_id":"abc-1","status":"SUCCESS","response":"SELECT 1;"}"#,
        );
        assert_eq!(ok.response, "SELECT 1;");
        assert_eq!(ok.session_id, "abc-1");
        assert!(!ok.has_error());

        let err = parse_json_output(
            r#"{"conversation_id":"","status":"ERROR","response":"","error":"bad model"}"#,
        );
        assert!(err.has_error());
        assert_eq!(err.error, "bad model");
    }
}
