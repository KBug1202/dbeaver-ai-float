use crate::agy::AgyClient;
use crate::capture::{
    capture_screenshot, detect_image_is_light_region, make_screenshot_path, prune_old_screenshots,
    CaptureError, CaptureMode, CaptureRegion,
};
use crate::prompt::build_screenshot_inline_prompt;
use crate::state::{load_session, load_settings, save_session};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow};

const SHOT_SESSION_ID: &str = "shot_session";
const KEEP_SCREENSHOTS: usize = 5;
const SHOT_WIDTH: u32 = 500;
const BOTTOM_MARGIN_X: i32 = 14;
const BOTTOM_MARGIN_Y: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct ShotPos {
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotAnswerPayload {
    pub seq: u64,
    pub text: String,
    /// "dark" (for light screen background) or "light" (for dark screen background)
    pub tone: String,
    pub region: Option<CaptureRegion>,
}

static ANSWER_SEQ: AtomicU64 = AtomicU64::new(0);
static PENDING_ANSWER: OnceLock<Mutex<Option<ShotAnswerPayload>>> = OnceLock::new();

fn pending_store() -> &'static Mutex<Option<ShotAnswerPayload>> {
    PENDING_ANSWER.get_or_init(|| Mutex::new(None))
}

#[tauri::command]
pub fn poll_pending_shot_answer() -> Option<ShotAnswerPayload> {
    pending_store().lock().ok().and_then(|g| g.clone())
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

fn monitor_bounds_for_focused(win: &WebviewWindow) -> Option<(i32, i32, i32, i32)> {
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
                            let mx = m.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                            let my = m.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                            let mw = m.get("width").and_then(|v| v.as_f64()).unwrap_or(1920.0);
                            let mh = m.get("height").and_then(|v| v.as_f64()).unwrap_or(1080.0);
                            let scale = m
                                .get("scale")
                                .and_then(|v| v.as_f64())
                                .unwrap_or(1.0)
                                .max(0.5);
                            let lw = (mw / scale).round() as i32;
                            let lh = (mh / scale).round() as i32;
                            return Some((mx, my, lw, lh));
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
        let mx = (pos.x as f64 / scale).round() as i32;
        let my = (pos.y as f64 / scale).round() as i32;
        let lw = (size.width as f64 / scale).round() as i32;
        let lh = (size.height as f64 / scale).round() as i32;
        return Some((mx, my, lw, lh));
    }
    None
}

fn compute_bottom_right_in_bounds(
    mon_x: i32,
    mon_y: i32,
    mon_w: i32,
    mon_h: i32,
    width: u32,
    height: u32,
    margin_x: i32,
    margin_y: i32,
) -> ShotPos {
    let x = (mon_x + mon_w - width as i32 - margin_x).max(mon_x + 8);
    let y = (mon_y + mon_h - height as i32 - margin_y).max(mon_y + 8);
    ShotPos { x, y }
}

fn compute_bottom_right(
    win: &WebviewWindow,
    width: u32,
    height: u32,
    margin_x: i32,
    margin_y: i32,
) -> Option<ShotPos> {
    let (mx, my, mw, mh) = monitor_bounds_for_focused(win)?;
    Some(compute_bottom_right_in_bounds(
        mx, my, mw, mh, width, height, margin_x, margin_y,
    ))
}

#[cfg(target_os = "linux")]
fn hyprctl_eval_ok(lua: &str) -> bool {
    if let Ok(out) = std::process::Command::new("hyprctl")
        .args(["eval", lua])
        .stdin(std::process::Stdio::null())
        .output()
    {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            return !stdout.contains("error:") && !stderr.contains("error:");
        }
    }
    false
}

#[cfg(target_os = "linux")]
fn hyprland_move_window(title: &str, pos: ShotPos) {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return;
    }
    let lua = format!(
        "hl.dispatch(hl.dsp.window.move({{x={}, y={}, window=\"title:^{}$\"}}))",
        pos.x, pos.y, title
    );
    if !hyprctl_eval_ok(&lua) {
        let arg = format!("exact {} {},title:^{}$", pos.x, pos.y, title);
        let _ = std::process::Command::new("hyprctl")
            .args(["dispatch", "movewindowpixel", &arg])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

#[cfg(target_os = "linux")]
fn hyprland_resize_window(title: &str, w: u32, h: u32) {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return;
    }
    let lua = format!(
        "hl.dispatch(hl.dsp.window.resize({{x={}, y={}, window=\"title:^{}$\"}}))",
        w, h, title
    );
    if !hyprctl_eval_ok(&lua) {
        let arg = format!("exact {} {},title:^{}$", w, h, title);
        let _ = std::process::Command::new("hyprctl")
            .args(["dispatch", "resizewindowpixel", &arg])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

fn apply_position(win: &WebviewWindow, title: &str, pos: ShotPos) {
    let _ = win.set_position(LogicalPosition::new(pos.x as f64, pos.y as f64));
    #[cfg(target_os = "linux")]
    hyprland_move_window(title, pos);
    let _ = title;
}

fn apply_size_and_position(win: &WebviewWindow, title: &str, w: u32, h: u32, pos: ShotPos) {
    let _ = win.set_size(LogicalSize::new(w as f64, h as f64));
    let _ = win.set_position(LogicalPosition::new(pos.x as f64, pos.y as f64));
    #[cfg(target_os = "linux")]
    {
        hyprland_resize_window(title, w, h);
        hyprland_move_window(title, pos);
    }
    let _ = title;
}

fn compute_top_right(
    win: &WebviewWindow,
    width: u32,
    margin_x: i32,
    margin_y: i32,
) -> Option<ShotPos> {
    let (mx, my, mw, _) = monitor_bounds_for_focused(win)?;
    let x = (mx + mw - width as i32 - margin_x).max(mx + 8);
    let y = my + margin_y;
    Some(ShotPos { x, y })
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

fn estimate_initial_size(text: &str) -> (u32, u32) {
    let w = SHOT_WIDTH;
    let chars_per_line = ((w.saturating_sub(24)) / 8).max(24) as usize;
    let mut lines: usize = 0;
    for raw_line in text.trim().lines() {
        let len = raw_line.chars().count();
        lines += ((len.max(1) + chars_per_line - 1) / chars_per_line).max(1);
    }
    let lines = lines.max(1);
    let h = ((lines * 19 + 18) as u32).clamp(44, 340);
    (w, h)
}

fn deliver_answer_to_window(app: &AppHandle, text: &str, tone: &str) {
    let seq = ANSWER_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    let payload = ShotAnswerPayload {
        seq,
        text: text.to_string(),
        tone: tone.to_string(),
        region: None,
    };
    if let Ok(mut guard) = pending_store().lock() {
        *guard = Some(payload.clone());
    }

    // Immediately show & position at bottom-right from Rust so Wayland/WebKitGTK
    // realizes the window without waiting on a hidden-window requestAnimationFrame.
    let (init_w, init_h) = estimate_initial_size(text);
    present_shot_answer(app.clone(), init_w, init_h, None);

    if let Some(ans) = app.get_webview_window("shot-answer") {
        if let Ok(json_str) = serde_json::to_string(&payload) {
            let _ = ans.eval(&format!(
                "window.__setShotAnswer && window.__setShotAnswer({json_str})"
            ));
        }
        let _ = ans.emit("shot-answer-payload", &payload);
    }
}

#[tauri::command]
pub fn present_shot_answer(
    app: AppHandle,
    width: u32,
    height: u32,
    _region: Option<CaptureRegion>,
) {
    let Some(ans) = app.get_webview_window("shot-answer") else {
        return;
    };
    let w = width.clamp(320, 540);
    let h = height.clamp(44, 340);
    let _ = ans.set_content_protected(crate::is_content_protected(&app));
    let _ = ans.set_size(LogicalSize::new(w as f64, h as f64));

    let target_pos = compute_bottom_right(&ans, w, h, BOTTOM_MARGIN_X, BOTTOM_MARGIN_Y);
    if let Some(pos) = target_pos {
        let _ = ans.set_position(LogicalPosition::new(pos.x as f64, pos.y as f64));
    }
    let _ = ans.show();

    if let Some(pos) = target_pos {
        apply_size_and_position(&ans, "agy-shot-answer", w, h, pos);
        let ans_clone = ans.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(25));
            apply_size_and_position(&ans_clone, "agy-shot-answer", w, h, pos);
            let _ = ans_clone.set_focus();
            #[cfg(target_os = "linux")]
            if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
                std::thread::sleep(Duration::from_millis(70));
                apply_size_and_position(&ans_clone, "agy-shot-answer", w, h, pos);
            }
        });
    } else {
        let _ = ans.set_focus();
    }
}

#[tauri::command]
pub fn hide_shot_answer(app: AppHandle) {
    if let Ok(mut guard) = pending_store().lock() {
        *guard = None;
    }
    if let Some(ans) = app.get_webview_window("shot-answer") {
        let _ = ans.hide();
    }
}

fn fallback_inverted_tone() -> &'static str {
    if crate::theme::system_is_dark() {
        "light"
    } else {
        "dark"
    }
}

pub fn spawn_hotkey_shot(handle: AppHandle, base: PathBuf, capture_mode: CaptureMode) {
    std::thread::spawn(move || {
        if crate::hide_all_overlay_windows(&handle) {
            std::thread::sleep(Duration::from_millis(120));
        }

        let cli_cwd = base.join("cli-cwd").join(SHOT_SESSION_ID);
        let shot_path = match make_screenshot_path(&cli_cwd) {
            Ok(p) => p,
            Err(e) => {
                deliver_answer_to_window(
                    &handle,
                    &format!("Lỗi lưu ảnh: {e}"),
                    fallback_inverted_tone(),
                );
                return;
            }
        };

        let protected = crate::is_content_protected(&handle);
        match capture_screenshot(capture_mode, &shot_path, protected) {
            Ok(_) => {}
            Err(CaptureError::Cancelled) => {
                return;
            }
            Err(CaptureError::Failed(msg)) => {
                deliver_answer_to_window(
                    &handle,
                    &format!("Lỗi chụp màn hình: {msg}"),
                    fallback_inverted_tone(),
                );
                return;
            }
        }

        // Sample brightness (bottom-right quadrant for full-screen shots) for contrasting text
        let is_light_bg =
            detect_image_is_light_region(&shot_path, capture_mode == CaptureMode::Full)
                .unwrap_or_else(|| !crate::theme::system_is_dark());
        let tone = if is_light_bg { "dark" } else { "light" };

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
                    deliver_answer_to_window(
                        &handle,
                        "Antigravity CLI không trả về nội dung.",
                        tone,
                    );
                    return;
                }
                if !res.session_id.is_empty() {
                    session.gemini_session_id = res.session_id;
                }
                session.add_turn("[Screenshot]", &answer);
                let _ = save_session(&base, &session);
                deliver_answer_to_window(&handle, &answer, tone);
            }
            Err(err) => {
                deliver_answer_to_window(&handle, &format!("Lỗi: {err}"), tone);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_flush_bottom_right_inside_monitor() {
        let pos = compute_bottom_right_in_bounds(0, 0, 1920, 1200, 500, 140, 14, 10);
        assert_eq!(pos, ShotPos { x: 1406, y: 1050 });
    }

    #[test]
    fn estimates_compact_initial_size() {
        let (w, h) = estimate_initial_size("Đáp án: C");
        assert_eq!(w, SHOT_WIDTH);
        assert!(h >= 44 && h <= 80);
    }
}
