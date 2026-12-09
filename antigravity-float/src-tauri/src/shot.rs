use crate::agy::AgyClient;
use crate::capture::{
    capture_screenshot, make_screenshot_path, prune_old_screenshots, CaptureError, CaptureMode,
};
use crate::prompt::build_screenshot_inline_prompt;
use crate::state::{data_dir, load_session, load_settings, save_session};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow};

const SHOT_SESSION_ID: &str = "shot_session";
const SHOT_POS_FILE: &str = "shot-answer-pos.json";
const KEEP_SCREENSHOTS: usize = 5;
const EDGE_MARGIN: i32 = 18;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct ShotPos {
    x: i32,
    y: i32,
}

pub fn init_shot_windows(app: &AppHandle) {
    let protected = crate::is_content_protected(app);
    if let Some(dot) = app.get_webview_window("shot-dot") {
        let _ = dot.set_content_protected(protected);
        let _ = dot.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
        #[cfg(windows)]
        {
            let _ = dot.set_ignore_cursor_events(true);
        }
        position_top_right(&dot, "agy-shot-dot", 16, 4, 10);
    }
    if let Some(ans) = app.get_webview_window("shot-answer") {
        let _ = ans.set_content_protected(protected);
        let _ = ans.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
    }
}

fn load_saved_pos(base: &Path) -> Option<ShotPos> {
    let raw = fs::read_to_string(base.join(SHOT_POS_FILE)).ok()?;
    serde_json::from_str::<ShotPos>(&raw).ok()
}

fn save_pos(base: &Path, pos: ShotPos) {
    let _ = fs::create_dir_all(base);
    if let Ok(json) = serde_json::to_string(&pos) {
        let _ = fs::write(base.join(SHOT_POS_FILE), json);
    }
}

fn read_window_pos(win: &WebviewWindow, title: &str) -> Option<ShotPos> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            if let Ok(out) = std::process::Command::new("hyprctl")
                .args(["clients", "-j"])
                .stdin(std::process::Stdio::null())
                .output()
            {
                if out.status.success() {
                    if let Ok(serde_json::Value::Array(clients)) =
                        serde_json::from_slice::<serde_json::Value>(&out.stdout)
                    {
                        for c in clients {
                            if c.get("title").and_then(|v| v.as_str()) == Some(title) {
                                if let Some(at) = c.get("at").and_then(|v| v.as_array()) {
                                    if at.len() == 2 {
                                        if let (Some(x), Some(y)) =
                                            (at[0].as_i64(), at[1].as_i64())
                                        {
                                            return Some(ShotPos {
                                                x: x as i32,
                                                y: y as i32,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let _ = title;
    win.outer_position().ok().map(|p| ShotPos { x: p.x, y: p.y })
}

fn compute_bottom_right(win: &WebviewWindow, width: u32, height: u32, margin: i32) -> Option<ShotPos> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            if let Ok(out) = std::process::Command::new("hyprctl")
                .args(["monitors", "-j"])
                .stdin(std::process::Stdio::null())
                .output()
            {
                if out.status.success() {
                    if let Ok(serde_json::Value::Array(monitors)) =
                        serde_json::from_slice::<serde_json::Value>(&out.stdout)
                    {
                        let target = monitors
                            .iter()
                            .find(|m| m.get("focused").and_then(|v| v.as_bool()) == Some(true))
                            .or_else(|| monitors.first());
                        if let Some(m) = target {
                            let mx = m.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as f64;
                            let my = m.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as f64;
                            let mw = m.get("width").and_then(|v| v.as_f64()).unwrap_or(1920.0);
                            let mh = m.get("height").and_then(|v| v.as_f64()).unwrap_or(1080.0);
                            let scale = m.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0).max(0.5);
                            let lw = mw / scale;
                            let lh = mh / scale;
                            let x = (mx + lw - width as f64 - margin as f64).max(mx + 8.0) as i32;
                            let y = (my + lh - height as f64 - margin as f64).max(my + 8.0) as i32;
                            return Some(ShotPos { x, y });
                        }
                    }
                }
            }
        }
    }

    if let Ok(Some(mon)) = win.primary_monitor() {
        let scale = mon.scale_factor().max(0.5);
        let pos = mon.position();
        let size = mon.size();
        let lw = size.width as f64 / scale;
        let lh = size.height as f64 / scale;
        let mx = pos.x as f64 / scale;
        let my = pos.y as f64 / scale;
        let x = (mx + lw - width as f64 - margin as f64).max(mx + 8.0) as i32;
        let y = (my + lh - height as f64 - margin as f64).max(my + 8.0) as i32;
        return Some(ShotPos { x, y });
    }
    None
}

fn apply_position(win: &WebviewWindow, title: &str, pos: ShotPos) {
    let _ = win.set_position(LogicalPosition::new(pos.x as f64, pos.y as f64));
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            let arg = format!("exact {} {},title:^{}$", pos.x, pos.y, title);
            let _ = std::process::Command::new("hyprctl")
                .args(["dispatch", "movewindowpixel", &arg])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        }
    }
    let _ = title;
}

fn compute_top_right(win: &WebviewWindow, width: u32, margin_x: i32, margin_y: i32) -> Option<ShotPos> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            if let Ok(out) = std::process::Command::new("hyprctl")
                .args(["monitors", "-j"])
                .stdin(std::process::Stdio::null())
                .output()
            {
                if out.status.success() {
                    if let Ok(serde_json::Value::Array(monitors)) =
                        serde_json::from_slice::<serde_json::Value>(&out.stdout)
                    {
                        let target = monitors
                            .iter()
                            .find(|m| m.get("focused").and_then(|v| v.as_bool()) == Some(true))
                            .or_else(|| monitors.first());
                        if let Some(m) = target {
                            let mx = m.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as f64;
                            let my = m.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as f64;
                            let mw = m.get("width").and_then(|v| v.as_f64()).unwrap_or(1920.0);
                            let scale = m.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0).max(0.5);
                            let lw = mw / scale;
                            let x = (mx + lw - width as f64 - margin_x as f64).max(mx + 8.0) as i32;
                            let y = (my + margin_y as f64) as i32;
                            return Some(ShotPos { x, y });
                        }
                    }
                }
            }
        }
    }

    if let Ok(Some(mon)) = win.primary_monitor() {
        let scale = mon.scale_factor().max(0.5);
        let pos = mon.position();
        let size = mon.size();
        let lw = size.width as f64 / scale;
        let mx = pos.x as f64 / scale;
        let my = pos.y as f64 / scale;
        let x = (mx + lw - width as f64 - margin_x as f64).max(mx + 8.0) as i32;
        let y = (my + margin_y as f64) as i32;
        return Some(ShotPos { x, y });
    }
    None
}

pub(crate) fn position_top_right(
    win: &WebviewWindow,
    title: &str,
    width: u32,
    margin_x: i32,
    margin_y: i32,
) {
    let Some(pos) = compute_top_right(win, width, margin_x, margin_y) else {
        return;
    };
    apply_position(win, title, pos);
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            let win_clone = win.clone();
            let title_owned = title.to_string();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(25));
                apply_position(&win_clone, &title_owned, pos);
                std::thread::sleep(Duration::from_millis(60));
                apply_position(&win_clone, &title_owned, pos);
            });
        }
    }
}

fn show_shot_dot(app: &AppHandle) {
    if let Some(dot) = app.get_webview_window("shot-dot") {
        let _ = dot.set_content_protected(crate::is_content_protected(app));
        let _ = dot.show();
        position_top_right(&dot, "agy-shot-dot", 16, 4, 10);
        let _ = dot.eval("window.__setShotDot && window.__setShotDot(true)");
    }
}

fn hide_shot_dot(app: &AppHandle) {
    if let Some(dot) = app.get_webview_window("shot-dot") {
        let _ = dot.eval("window.__setShotDot && window.__setShotDot(false)");
        let _ = dot.hide();
    }
}

fn deliver_answer_to_window(app: &AppHandle, text: &str) {
    if let Some(ans) = app.get_webview_window("shot-answer") {
        if let Ok(json_str) = serde_json::to_string(text) {
            let _ = ans.eval(&format!(
                "window.__setShotAnswer && window.__setShotAnswer({json_str})"
            ));
        } else {
            let _ = ans.emit("shot-answer-text", text);
        }
    }
}

#[tauri::command]
pub fn present_shot_answer(app: AppHandle, width: u32, height: u32) {
    let Some(ans) = app.get_webview_window("shot-answer") else {
        return;
    };
    let w = width.clamp(200, 640);
    let h = height.clamp(42, 460);
    let _ = ans.set_content_protected(crate::is_content_protected(&app));
    let _ = ans.set_size(LogicalSize::new(w as f64, h as f64));
    let _ = ans.show();

    let base = data_dir();
    let target_pos = load_saved_pos(&base)
        .or_else(|| compute_bottom_right(&ans, w, h, EDGE_MARGIN));

    if let Some(pos) = target_pos {
        // Brief yield so Hyprland maps the window before movewindowpixel
        let ans_clone = ans.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(25));
            apply_position(&ans_clone, "agy-shot-answer", pos);
            let _ = ans_clone.set_focus();
        });
    } else {
        let _ = ans.set_focus();
    }
}

#[tauri::command]
pub fn hide_shot_answer(app: AppHandle) {
    if let Some(ans) = app.get_webview_window("shot-answer") {
        let base = data_dir();
        if let Some(pos) = read_window_pos(&ans, "agy-shot-answer") {
            save_pos(&base, pos);
        }
        let _ = ans.hide();
    }
}

pub fn spawn_hotkey_shot(handle: AppHandle, base: PathBuf, capture_mode: CaptureMode) {
    std::thread::spawn(move || {
        // Save shot-answer position if visible, then hide ALL overlay windows before capturing
        if let Some(ans) = handle.get_webview_window("shot-answer") {
            if ans.is_visible().unwrap_or(false) {
                if let Some(pos) = read_window_pos(&ans, "agy-shot-answer") {
                    save_pos(&base, pos);
                }
            }
        }
        if crate::hide_all_overlay_windows(&handle) {
            std::thread::sleep(Duration::from_millis(120));
        }

        let cli_cwd = base.join("cli-cwd").join(SHOT_SESSION_ID);
        let shot_path = match make_screenshot_path(&cli_cwd) {
            Ok(p) => p,
            Err(e) => {
                deliver_answer_to_window(&handle, &format!("Lỗi lưu ảnh: {e}"));
                return;
            }
        };

        let protected = crate::is_content_protected(&handle);
        match capture_screenshot(capture_mode, &shot_path, protected) {
            Ok(()) => {}
            Err(CaptureError::Cancelled) => {
                // Silent cancel: do not show dot or answer window
                return;
            }
            Err(CaptureError::Failed(msg)) => {
                deliver_answer_to_window(&handle, &format!("Lỗi chụp màn hình: {msg}"));
                return;
            }
        }

        show_shot_dot(&handle);

        let settings = load_settings(&base);
        let mut session = load_session(&base, SHOT_SESSION_ID, "Screenshot", "General");
        let img_str = shot_path.to_string_lossy().to_string();

        let resume_id = session.gemini_session_id.clone();
        let fallback = if resume_id.is_empty() {
            Some(session.recent_turns.as_slice())
        } else {
            None
        };
        let full_prompt = build_screenshot_inline_prompt("", fallback, &img_str);
        let agy = AgyClient::default();

        let result = match agy.send_prompt(&settings, &cli_cwd, &full_prompt, &resume_id) {
            Ok(r) => Ok(r),
            Err(err) if !resume_id.is_empty() => {
                let retry_prompt = build_screenshot_inline_prompt(
                    "",
                    Some(session.recent_turns.as_slice()),
                    &img_str,
                );
                agy.send_prompt(&settings, &cli_cwd, &retry_prompt, "")
                    .map_err(|_| err)
            }
            Err(err) => Err(err),
        };

        hide_shot_dot(&handle);
        prune_old_screenshots(&cli_cwd.join("screenshots"), KEEP_SCREENSHOTS);

        match result {
            Ok(res) => {
                let answer = res.response.trim().to_string();
                if answer.is_empty() {
                    deliver_answer_to_window(&handle, "Antigravity CLI không trả về nội dung.");
                    return;
                }
                if !res.session_id.is_empty() {
                    session.gemini_session_id = res.session_id;
                }
                session.add_turn("[Screenshot]", &answer);
                let _ = save_session(&base, &session);
                deliver_answer_to_window(&handle, &answer);
            }
            Err(err) => {
                deliver_answer_to_window(&handle, &format!("Lỗi: {err}"));
            }
        }
    });
}
