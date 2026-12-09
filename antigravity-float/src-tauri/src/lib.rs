mod adapters;
mod agy;
mod capture;
mod gemini_api;
mod mcp;
mod prompt;
mod providers;
mod shot;
mod single_instance;
mod state;
mod theme;

use adapters::{AdapterRegistry, TargetContext, TargetDescriptor};
use agy::AgyClient;
use capture::{
    capture_screenshot, clear_screenshots_dir, is_dbeaver_active_or_previous,
    make_screenshot_path, prune_old_screenshots, CaptureError, CaptureMode,
};
use prompt::{
    build_inline_text_prompt, build_prompt, build_screenshot_inline_prompt,
    build_screenshot_sql_prompt, clean_sql, format_question_comments, PromptMode,
};
use serde::Serialize;
use serde_json::json;
use state::{
    data_dir, load_session, load_settings, mask_api_key, sanitize_key, save_session, save_settings,
    AiProvider, ChatSettings, DeliveryMode, InsertMode, OutputRoute, ThemePalette,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

const INLINE_SESSION_ID: &str = "inline_general";
const KEEP_SCREENSHOTS: usize = 5;

struct AppState {
    registry: AdapterRegistry,
    agy: AgyClient,
    settings: Mutex<ChatSettings>,
    current_mode: Mutex<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ContextBundle {
    context: TargetContext,
    has_session: bool,
    selected_tables: Vec<String>,
    prompt_history: Vec<String>,
    insert_mode: InsertMode,
    delivery_mode: DeliveryMode,
    typing_delay_ms: u64,
    model: String,
    output_route: OutputRoute,
    dbeaver_focused: bool,
    provider: AiProvider,
    effective_provider: String,
    detected_providers: Vec<String>,
    has_api_key: bool,
    api_key_masked: String,
    gemini_model: String,
    openai_base_url: String,
    openai_model: String,
    claude_model: String,
    ollama_base_url: String,
    ollama_model: String,
    theme: ThemePalette,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SendResponse {
    ok: bool,
    is_question: bool,
    elapsed_sec: f64,
    dialect: String,
    message: String,
    prompt_history: Vec<String>,
    inline_answer: Option<String>,
    routed_to: String,
}

fn resolve_use_dbeaver(
    route: &OutputRoute,
    ctx: &TargetContext,
    dbeaver_focused_hint: Option<bool>,
) -> Result<bool, String> {
    match route {
        OutputRoute::Inline => Ok(false),
        OutputRoute::DBeaver => {
            if !ctx.bridge_online {
                Err(
                    "Chế độ DBeaver đang bật nhưng DBeaver chưa chạy (dùng /inline hoặc /output auto để trả lời tại chỗ)."
                        .to_string(),
                )
            } else if !ctx.has_editor {
                Err(
                    "Chế độ DBeaver đang bật nhưng chưa mở tab SQL Script (dùng /inline hoặc /output auto để trả lời tại chỗ)."
                        .to_string(),
                )
            } else {
                Ok(true)
            }
        }
        OutputRoute::Auto => {
            if !ctx.bridge_online || !ctx.has_editor {
                Ok(false)
            } else {
                Ok(dbeaver_focused_hint
                    .or_else(is_dbeaver_active_or_previous)
                    .unwrap_or(true))
            }
        }
    }
}

fn move_screenshot_into_cwd(src: &Path, cli_cwd: &Path) -> Result<PathBuf, String> {
    let target_dir = cli_cwd.join("screenshots");
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Không thể tạo thư mục screenshots: {e}"))?;
    if src.starts_with(&target_dir) {
        return Ok(src.to_path_buf());
    }
    let file_name = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("shot.png");
    let dst = target_dir.join(file_name);
    if fs::rename(src, &dst).is_err() {
        fs::copy(src, &dst).map_err(|e| format!("Không thể chép ảnh vào workspace: {e}"))?;
        let _ = fs::remove_file(src);
    }
    Ok(dst)
}

/// Show the tiny monochrome indicator dot when the main bar is ghost/invisible/hidden.
fn set_indicator(app: &AppHandle, state: &str) {
    let mode = app
        .try_state::<Arc<AppState>>()
        .and_then(|s| s.current_mode.lock().ok().map(|m| m.clone()))
        .unwrap_or_default();
    let main_hidden = app
        .get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .map(|v| !v)
        .unwrap_or(false);
    if !(mode == "ghost" || mode == "invisible" || main_hidden) {
        return;
    }
    if let Some(ind) = app.get_webview_window("indicator") {
        position_indicator(&ind);
        let _ = ind.show();
        let _ = ind.eval(&format!(
            "window.__setIndicator && window.__setIndicator('{}')",
            state.replace('\'', "")
        ));
    }
}

fn position_indicator(ind: &tauri::WebviewWindow) {
    if let Ok(Some(mon)) = ind.primary_monitor() {
        let size = mon.size();
        let pos = mon.position();
        let x = pos.x + size.width as i32 - 24;
        let _ = ind.set_position(tauri::PhysicalPosition::new(x, pos.y + 14));
    }
}

#[tauri::command]
fn set_theme_config(
    action: String,
    value: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    let base = data_dir();
    let mut guard = app_state.settings.lock().map_err(|e| e.to_string())?;
    let v = value.trim().to_lowercase();
    let msg = match action.trim().to_lowercase().as_str() {
        "auto" => {
            guard.theme.preset = "auto".into();
            "auto".to_string()
        }
        "preset" => {
            if !theme::PRESETS.contains(&v.as_str()) {
                return Err(format!("Preset không hợp lệ. Dùng: {}", theme::PRESETS.join(", ")));
            }
            guard.theme.preset = v.clone();
            v
        }
        p if theme::PRESETS.contains(&p) => {
            guard.theme.preset = p.to_string();
            p.to_string()
        }
        "bg" => {
            if !theme::is_hex_color(&v) {
                return Err("Màu không hợp lệ (ví dụ #2f2f2f).".into());
            }
            guard.theme.bg_override = Some(v.clone());
            v
        }
        "border" => {
            if !theme::is_hex_color(&v) {
                return Err("Màu không hợp lệ (ví dụ #4a4a4a).".into());
            }
            guard.theme.border_override = Some(v.clone());
            v
        }
        "radius" => {
            let px: u32 = v.trim_end_matches("px").parse().map_err(|_| "Radius phải là số px (0-24).".to_string())?;
            guard.theme.radius_override = Some(px.min(24));
            px.min(24).to_string()
        }
        "reset" => {
            guard.theme = state::ThemeConfig::default();
            "reset".to_string()
        }
        other => return Err(format!("Lệnh theme không hợp lệ: {other}")),
    };
    save_settings(&base, &guard)?;
    Ok(msg)
}

#[tauri::command]
fn list_targets(app_state: State<'_, Arc<AppState>>) -> Vec<TargetDescriptor> {
    app_state.registry.list()
}

#[tauri::command]
async fn poll_target_context(
    target_id: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<ContextBundle, String> {
    let state = Arc::clone(&app_state);
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = state
            .registry
            .get(&target_id)
            .ok_or_else(|| format!("Target không tồn tại: {target_id}"))?;
        let ctx = adapter.poll_context();
        let base = data_dir();
        let settings = state
            .settings
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        let dbeaver_focused = is_dbeaver_active_or_previous().unwrap_or(ctx.bridge_online && ctx.has_editor);
        let session = if ctx.bridge_online && ctx.has_editor {
            load_session(&base, &ctx.connection_id, &ctx.connection_name, &ctx.dialect)
        } else {
            load_session(&base, INLINE_SESSION_ID, "General", "Inline")
        };
        let has_api_key = gemini_api::resolve_api_key(&settings).is_some()
            || !settings.openai_api_key.trim().is_empty()
            || !settings.claude_api_key.trim().is_empty();
        let api_key_masked = match settings.provider {
            AiProvider::OpenAi => mask_api_key(&settings.openai_api_key),
            AiProvider::ClaudeApi => mask_api_key(&settings.claude_api_key),
            _ => mask_api_key(&settings.api_key),
        };
        let effective_provider = providers::resolve_effective_provider(&settings)
            .map(|p| p.display_name().to_string())
            .unwrap_or_else(|| "Chưa cấu hình".to_string());
        let detected_providers = providers::detect_installed_summary(&settings);
        Ok(ContextBundle {
            has_session: !session.gemini_session_id.is_empty(),
            selected_tables: session.selected_tables,
            prompt_history: session.prompt_history,
            insert_mode: settings.insert_mode.clone(),
            delivery_mode: settings.delivery_mode.clone(),
            typing_delay_ms: settings.typing_delay_ms,
            model: settings.model.clone(),
            output_route: settings.output_route.clone(),
            dbeaver_focused,
            provider: settings.provider.clone(),
            effective_provider,
            detected_providers,
            has_api_key,
            api_key_masked,
            gemini_model: settings.gemini_model.clone(),
            openai_base_url: settings.openai_base_url.clone(),
            openai_model: settings.openai_model.clone(),
            claude_model: settings.claude_model.clone(),
            ollama_base_url: settings.ollama_base_url.clone(),
            ollama_model: settings.ollama_model.clone(),
            theme: theme::resolve(ctx.theme.as_ref(), &settings.theme),
            context: ctx,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn send_prompt(
    app: AppHandle,
    target_id: String,
    raw_prompt: String,
    dbeaver_focused_hint: Option<bool>,
    app_state: State<'_, Arc<AppState>>,
) -> Result<SendResponse, String> {
    set_indicator(&app, "busy");
    let app_ind = app.clone();
    let result = (async move {
    let state = Arc::clone(&app_state);
    tauri::async_runtime::spawn_blocking(move || {
        let trimmed = raw_prompt.trim();
        if trimmed.is_empty() {
            return Err("Prompt trống.".to_string());
        }
        let adapter = state
            .registry
            .get(&target_id)
            .ok_or_else(|| format!("Target không tồn tại: {target_id}"))?;

        let ctx = adapter.poll_context();
        let base = data_dir();
        let settings = state
            .settings
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| load_settings(&base));

        let use_dbeaver = resolve_use_dbeaver(&settings.output_route, &ctx, dbeaver_focused_hint)?;

        if !use_dbeaver {
            let mut session = load_session(&base, INLINE_SESSION_ID, "General", "Inline");
            session.add_prompt_history(trimmed);
            let _ = save_session(&base, &session);

            let resume_id = session.gemini_session_id.clone();
            let fallback = if resume_id.is_empty() {
                Some(session.recent_turns.as_slice())
            } else {
                None
            };
            let full_prompt = build_inline_text_prompt(trimmed, fallback);
            let cli_cwd = base.join("cli-cwd").join(INLINE_SESSION_ID);

            let start = Instant::now();
            let sys = "You are a concise, helpful assistant. Answer directly in the same language as the user, with no fluff.";
            let retry_prompt =
                build_inline_text_prompt(trimmed, Some(session.recent_turns.as_slice()));
            let reply = providers::dispatch_prompt(
                &state.agy,
                &settings,
                &cli_cwd,
                sys,
                &full_prompt,
                &retry_prompt,
                &session.recent_turns,
                trimmed,
                &resume_id,
            )?;
            let answer = reply.response.trim().to_string();
            let new_session_id = reply.session_id;

            if answer.is_empty() {
                return Err("AI không trả về nội dung.".to_string());
            }

            if !new_session_id.is_empty() {
                session.gemini_session_id = new_session_id;
            }
            session.add_turn(trimmed, &answer);
            let _ = save_session(&base, &session);

            let elapsed = start.elapsed().as_secs_f64();
            return Ok(SendResponse {
                ok: true,
                is_question: true,
                elapsed_sec: elapsed,
                dialect: "Inline".to_string(),
                message: format!("Đã trả lời ({elapsed:.1}s) | Tại chỗ"),
                prompt_history: session.prompt_history,
                inline_answer: Some(answer),
                routed_to: "inline".to_string(),
            });
        }

        let mut session =
            load_session(&base, &ctx.connection_id, &ctx.connection_name, &ctx.dialect);
        session.add_prompt_history(trimmed);
        let _ = save_session(&base, &session);

        let schema = adapter.fetch_schema(&session.selected_tables)?;
        let mode = PromptMode::detect(trimmed);

        let resume_id = session.gemini_session_id.clone();
        let schema_changed = schema.schema_digest != session.schema_digest;
        let include_schema = resume_id.is_empty() || schema_changed;
        let fallback = if resume_id.is_empty() {
            Some(session.recent_turns.as_slice())
        } else {
            None
        };

        let full_prompt = build_prompt(
            &mode,
            &schema.dialect,
            &schema.schema_text,
            include_schema,
            &ctx.selected_sql,
            fallback,
        );

        let cli_cwd = base
            .join("cli-cwd")
            .join(sanitize_key(&session.connection_id));

        let start = Instant::now();
        let sys_prompt = build_prompt(
            &mode,
            &schema.dialect,
            &schema.schema_text,
            true,
            &ctx.selected_sql,
            None,
        );
        let retry_prompt = build_prompt(
            &mode,
            &schema.dialect,
            &schema.schema_text,
            true,
            &ctx.selected_sql,
            Some(session.recent_turns.as_slice()),
        );
        let reply = providers::dispatch_prompt(
            &state.agy,
            &settings,
            &cli_cwd,
            &sys_prompt,
            &full_prompt,
            &retry_prompt,
            &session.recent_turns,
            &mode.body,
            &resume_id,
        )?;
        let raw_response = reply.response;
        let new_session_id = reply.session_id;

        let formatted = if mode.is_question() {
            format_question_comments(&raw_response)
        } else {
            clean_sql(&raw_response)
        };

        if formatted.trim().is_empty() {
            return Err("AI không trả về nội dung.".to_string());
        }

        let delivery = if mode.is_question() {
            DeliveryMode::AutoType
        } else {
            settings.delivery_mode.clone()
        };

        adapter.apply_output(
            &formatted,
            settings.insert_mode.clone(),
            delivery.clone(),
            settings.typing_delay_ms,
        )?;

        if !new_session_id.is_empty() {
            session.gemini_session_id = new_session_id;
        }
        session.schema_digest = schema.schema_digest;
        session.add_turn(trimmed, &formatted);
        let _ = save_session(&base, &session);

        let elapsed = start.elapsed().as_secs_f64();
        let msg = if mode.is_question() {
            format!("Đang gõ trả lời ({elapsed:.1}s) | {}", schema.dialect)
        } else if delivery == DeliveryMode::Guided {
            format!(
                "Sẵn sàng gõ ({} ký tự) | {}",
                formatted.chars().count(),
                schema.dialect
            )
        } else {
            format!("Đang tự gõ SQL ({elapsed:.1}s) | {}", schema.dialect)
        };

        Ok(SendResponse {
            ok: true,
            is_question: mode.is_question(),
            elapsed_sec: elapsed,
            dialect: schema.dialect.clone(),
            message: msg,
            prompt_history: session.prompt_history,
            inline_answer: None,
            routed_to: "dbeaver".to_string(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
    })
    .await;
    set_indicator(&app_ind, if result.is_ok() { "ready" } else { "error" });
    result
}

fn execute_screenshot_prompt(
    state: &Arc<AppState>,
    target_id: &str,
    image_path: &Path,
    custom_prompt: &str,
    dbeaver_focused_hint: Option<bool>,
) -> Result<SendResponse, String> {
    let adapter = state
        .registry
        .get(target_id)
        .ok_or_else(|| format!("Target không tồn tại: {target_id}"))?;

    let ctx = adapter.poll_context();
    let base = data_dir();
    let settings = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| load_settings(&base));

    let use_dbeaver = resolve_use_dbeaver(&settings.output_route, &ctx, dbeaver_focused_hint)?;
    let trimmed = custom_prompt.trim();

    if !use_dbeaver {
        let mut session = load_session(&base, INLINE_SESSION_ID, "General", "Inline");
        if !trimmed.is_empty() {
            session.add_prompt_history(trimmed);
            let _ = save_session(&base, &session);
        }

        let cli_cwd = base.join("cli-cwd").join(INLINE_SESSION_ID);
        let final_img = move_screenshot_into_cwd(image_path, &cli_cwd)?;
        let img_str = final_img.to_string_lossy().to_string();

        let resume_id = session.gemini_session_id.clone();
        let fallback = if resume_id.is_empty() {
            Some(session.recent_turns.as_slice())
        } else {
            None
        };
        let full_prompt = build_screenshot_inline_prompt(trimmed, fallback, &img_str);

        let start = Instant::now();
        let result = match state
            .agy
            .send_prompt(&settings, &cli_cwd, &full_prompt, &resume_id)
        {
            Ok(r) => r,
            Err(err) if !resume_id.is_empty() => {
                let retry_prompt = build_screenshot_inline_prompt(
                    trimmed,
                    Some(session.recent_turns.as_slice()),
                    &img_str,
                );
                state
                    .agy
                    .send_prompt(&settings, &cli_cwd, &retry_prompt, "")
                    .map_err(|_| err)?
            }
            Err(err) => return Err(err),
        };

        let answer = result.response.trim().to_string();
        if answer.is_empty() {
            return Err("Antigravity CLI không trả về nội dung.".to_string());
        }

        if !result.session_id.is_empty() {
            session.gemini_session_id = result.session_id;
        }
        let turn_label = if trimmed.is_empty() {
            "[Screenshot]"
        } else {
            trimmed
        };
        session.add_turn(turn_label, &answer);
        let _ = save_session(&base, &session);
        prune_old_screenshots(&cli_cwd.join("screenshots"), KEEP_SCREENSHOTS);

        let elapsed = start.elapsed().as_secs_f64();
        return Ok(SendResponse {
            ok: true,
            is_question: true,
            elapsed_sec: elapsed,
            dialect: "Inline".to_string(),
            message: format!("Đã phân tích ảnh ({elapsed:.1}s) | Tại chỗ"),
            prompt_history: session.prompt_history,
            inline_answer: Some(answer),
            routed_to: "inline".to_string(),
        });
    }

    let mut session = load_session(&base, &ctx.connection_id, &ctx.connection_name, &ctx.dialect);
    if !trimmed.is_empty() {
        session.add_prompt_history(trimmed);
        let _ = save_session(&base, &session);
    }

    let schema = adapter.fetch_schema(&session.selected_tables)?;
    let mode = PromptMode::detect(trimmed);

    let cli_cwd = base
        .join("cli-cwd")
        .join(sanitize_key(&session.connection_id));
    let final_img = move_screenshot_into_cwd(image_path, &cli_cwd)?;
    let img_str = final_img.to_string_lossy().to_string();

    let resume_id = session.gemini_session_id.clone();
    let schema_changed = schema.schema_digest != session.schema_digest;
    let include_schema = resume_id.is_empty() || schema_changed;
    let fallback = if resume_id.is_empty() {
        Some(session.recent_turns.as_slice())
    } else {
        None
    };

    let full_prompt = build_screenshot_sql_prompt(
        &mode,
        &schema.dialect,
        &schema.schema_text,
        include_schema,
        &ctx.selected_sql,
        fallback,
        &img_str,
    );

    let start = Instant::now();
    let result = match state
        .agy
        .send_prompt(&settings, &cli_cwd, &full_prompt, &resume_id)
    {
        Ok(r) => r,
        Err(err) if !resume_id.is_empty() => {
            let retry_prompt = build_screenshot_sql_prompt(
                &mode,
                &schema.dialect,
                &schema.schema_text,
                true,
                &ctx.selected_sql,
                Some(session.recent_turns.as_slice()),
                &img_str,
            );
            state
                .agy
                .send_prompt(&settings, &cli_cwd, &retry_prompt, "")
                .map_err(|_| err)?
        }
        Err(err) => return Err(err),
    };

    let formatted = if mode.is_question() {
        format_question_comments(&result.response)
    } else {
        clean_sql(&result.response)
    };

    if formatted.trim().is_empty() {
        return Err("Antigravity CLI không trả về nội dung.".to_string());
    }

    let delivery = if mode.is_question() {
        DeliveryMode::AutoType
    } else {
        settings.delivery_mode.clone()
    };

    adapter.apply_output(
        &formatted,
        settings.insert_mode.clone(),
        delivery.clone(),
        settings.typing_delay_ms,
    )?;

    if !result.session_id.is_empty() {
        session.gemini_session_id = result.session_id;
    }
    session.schema_digest = schema.schema_digest;
    let turn_label = if trimmed.is_empty() {
        "[Screenshot SQL]"
    } else {
        trimmed
    };
    session.add_turn(turn_label, &formatted);
    let _ = save_session(&base, &session);
    prune_old_screenshots(&cli_cwd.join("screenshots"), KEEP_SCREENSHOTS);

    let elapsed = start.elapsed().as_secs_f64();
    let msg = if mode.is_question() {
        format!("Đang gõ trả lời từ ảnh ({elapsed:.1}s) | {}", schema.dialect)
    } else if delivery == DeliveryMode::Guided {
        format!(
            "Sẵn sàng gõ từ ảnh ({} ký tự) | {}",
            formatted.chars().count(),
            schema.dialect
        )
    } else {
        format!("Đang tự gõ SQL từ ảnh ({elapsed:.1}s) | {}", schema.dialect)
    };

    Ok(SendResponse {
        ok: true,
        is_question: mode.is_question(),
        elapsed_sec: elapsed,
        dialect: schema.dialect.clone(),
        message: msg,
        prompt_history: session.prompt_history,
        inline_answer: None,
        routed_to: "dbeaver".to_string(),
    })
}

#[tauri::command]
async fn capture_and_send_screenshot(
    app: AppHandle,
    target_id: String,
    mode: String,
    custom_prompt: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<SendResponse, String> {
    let state = Arc::clone(&app_state);
    tauri::async_runtime::spawn_blocking(move || {
        let cap_mode = if mode.eq_ignore_ascii_case("full") {
            CaptureMode::Full
        } else {
            CaptureMode::Region
        };

        let dbeaver_focused = is_dbeaver_active_or_previous();
        let win = app.get_webview_window("main");
        let was_visible = win
            .as_ref()
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(false);
        if was_visible {
            if let Some(ref w) = win {
                let _ = w.hide();
            }
            std::thread::sleep(Duration::from_millis(120));
        }

        let staging_cwd = data_dir().join("cli-cwd").join("_staging");
        let shot_path = make_screenshot_path(&staging_cwd)?;
        match capture_screenshot(cap_mode, &shot_path) {
            Ok(()) => {
                if let Some(ref w) = win {
                    let _ = w.show();
                    let _ = w.set_focus();
                    let _ = w.emit("agy-shot-sending", json!({ "mode": mode }));
                }
                set_indicator(&app, "busy");
                let r = execute_screenshot_prompt(
                    &state,
                    &target_id,
                    &shot_path,
                    &custom_prompt,
                    dbeaver_focused,
                );
                set_indicator(&app, if r.is_ok() { "ready" } else { "error" });
                r
            }
            Err(CaptureError::Cancelled) => {
                if was_visible {
                    if let Some(ref w) = win {
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
                Err("CANCELLED".to_string())
            }
            Err(CaptureError::Failed(msg)) => {
                if was_visible {
                    if let Some(ref w) = win {
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
                Err(msg)
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn send_captured_screenshot(
    app: AppHandle,
    target_id: String,
    image_path: String,
    custom_prompt: String,
    dbeaver_focused: Option<bool>,
    app_state: State<'_, Arc<AppState>>,
) -> Result<SendResponse, String> {
    set_indicator(&app, "busy");
    let app_ind = app.clone();
    let result = (async move {
    let state = Arc::clone(&app_state);
    tauri::async_runtime::spawn_blocking(move || {
        let path = PathBuf::from(image_path);
        execute_screenshot_prompt(&state, &target_id, &path, &custom_prompt, dbeaver_focused)
    })
    .await
    .map_err(|e| e.to_string())?
    })
    .await;
    set_indicator(&app_ind, if result.is_ok() { "ready" } else { "error" });
    result
}

#[tauri::command]
async fn cancel_request(
    target_id: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    app_state.agy.cancel_active();
    let state = Arc::clone(&app_state);
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(adapter) = state.registry.get(&target_id) {
            let _ = adapter.cancel_delivery();
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn reset_session(
    target_id: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    let state = Arc::clone(&app_state);
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = state
            .registry
            .get(&target_id)
            .ok_or_else(|| format!("Target không tồn tại: {target_id}"))?;
        let ctx = adapter.poll_context();
        let base = data_dir();

        let mut session =
            load_session(&base, &ctx.connection_id, &ctx.connection_name, &ctx.dialect);
        session.reset_session();
        save_session(&base, &session)?;
        clear_screenshots_dir(&base.join("cli-cwd").join(sanitize_key(&ctx.connection_id)));

        let mut inline_session = load_session(&base, INLINE_SESSION_ID, "General", "Inline");
        inline_session.reset_session();
        let _ = save_session(&base, &inline_session);
        clear_screenshots_dir(&base.join("cli-cwd").join(INLINE_SESSION_ID));

        Ok(format!("Đã tạo phiên chat mới | {}", ctx.dialect))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_selected_tables(
    target_id: String,
    tables: Vec<String>,
    app_state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    let state = Arc::clone(&app_state);
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = state
            .registry
            .get(&target_id)
            .ok_or_else(|| format!("Target không tồn tại: {target_id}"))?;
        let ctx = adapter.poll_context();
        let base = data_dir();
        let mut session =
            load_session(&base, &ctx.connection_id, &ctx.connection_name, &ctx.dialect);
        session.selected_tables = tables;
        session.schema_digest.clear();
        save_session(&base, &session)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_delivery_mode(
    mode: DeliveryMode,
    app_state: State<'_, Arc<AppState>>,
) -> Result<DeliveryMode, String> {
    let base = data_dir();
    let mut guard = app_state.settings.lock().map_err(|e| e.to_string())?;
    guard.delivery_mode = mode.clone();
    save_settings(&base, &guard)?;
    Ok(mode)
}

#[tauri::command]
fn set_insert_mode(
    mode: InsertMode,
    app_state: State<'_, Arc<AppState>>,
) -> Result<InsertMode, String> {
    let base = data_dir();
    let mut guard = app_state.settings.lock().map_err(|e| e.to_string())?;
    guard.insert_mode = mode.clone();
    save_settings(&base, &guard)?;
    Ok(mode)
}

#[tauri::command]
fn set_output_route(
    route: OutputRoute,
    app_state: State<'_, Arc<AppState>>,
) -> Result<OutputRoute, String> {
    let base = data_dir();
    let mut guard = app_state.settings.lock().map_err(|e| e.to_string())?;
    guard.output_route = route.clone();
    save_settings(&base, &guard)?;
    Ok(route)
}

#[tauri::command]
fn set_provider(
    provider: AiProvider,
    app_state: State<'_, Arc<AppState>>,
) -> Result<AiProvider, String> {
    let base = data_dir();
    let mut guard = app_state.settings.lock().map_err(|e| e.to_string())?;
    guard.provider = provider.clone();
    save_settings(&base, &guard)?;
    Ok(provider)
}

#[tauri::command]
fn set_api_key(
    api_key: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    let base = data_dir();
    let mut guard = app_state.settings.lock().map_err(|e| e.to_string())?;
    let trimmed = api_key.trim();
    let clear = trimmed.is_empty() || trimmed.eq_ignore_ascii_case("clear");
    let masked = match guard.provider {
        AiProvider::OpenAi => {
            if clear {
                guard.openai_api_key.clear();
            } else {
                guard.openai_api_key = trimmed.to_string();
            }
            mask_api_key(&guard.openai_api_key)
        }
        AiProvider::ClaudeApi => {
            if clear {
                guard.claude_api_key.clear();
            } else {
                guard.claude_api_key = trimmed.to_string();
            }
            mask_api_key(&guard.claude_api_key)
        }
        _ => {
            if clear {
                guard.api_key.clear();
            } else {
                guard.api_key = trimmed.to_string();
                guard.provider = AiProvider::GeminiApi;
            }
            mask_api_key(&guard.api_key)
        }
    };
    save_settings(&base, &guard)?;
    Ok(masked)
}

#[tauri::command]
fn set_base_url(
    base_url: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    let base = data_dir();
    let mut guard = app_state.settings.lock().map_err(|e| e.to_string())?;
    let trimmed = base_url.trim();
    let out = if guard.provider == AiProvider::Ollama {
        guard.ollama_base_url = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("default") {
            "http://127.0.0.1:11434/v1".to_string()
        } else {
            trimmed.to_string()
        };
        guard.ollama_base_url.clone()
    } else {
        guard.openai_base_url = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("default") {
            "https://api.openai.com/v1".to_string()
        } else {
            trimmed.to_string()
        };
        guard.openai_base_url.clone()
    };
    save_settings(&base, &guard)?;
    Ok(out)
}

#[tauri::command]
fn install_mcp_for_desktop_apps() -> Result<String, String> {
    mcp::install_mcp_configs()
}

#[tauri::command]
fn set_model(
    model: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    let base = data_dir();
    let mut guard = app_state.settings.lock().map_err(|e| e.to_string())?;
    let trimmed = model.trim();
    let is_def = trimmed.is_empty() || trimmed.eq_ignore_ascii_case("default");
    let out = match guard.provider {
        AiProvider::GeminiApi => {
            guard.gemini_model = if is_def { "gemini-2.5-flash".into() } else { trimmed.into() };
            guard.gemini_model.clone()
        }
        AiProvider::OpenAi => {
            guard.openai_model = if is_def { "gpt-4o-mini".into() } else { trimmed.into() };
            guard.openai_model.clone()
        }
        AiProvider::ClaudeApi => {
            guard.claude_model = if is_def { "claude-sonnet-4-20250514".into() } else { trimmed.into() };
            guard.claude_model.clone()
        }
        AiProvider::Ollama => {
            guard.ollama_model = if is_def { "qwen2.5-coder:7b".into() } else { trimmed.into() };
            guard.ollama_model.clone()
        }
        _ => {
            guard.model = if is_def { String::new() } else { trimmed.into() };
            guard.model.clone()
        }
    };
    save_settings(&base, &guard)?;
    Ok(out)
}

#[tauri::command]
fn set_typing_speed(
    delay_ms: u64,
    app_state: State<'_, Arc<AppState>>,
) -> Result<u64, String> {
    let base = data_dir();
    let clamped = delay_ms.clamp(25, 250);
    let mut guard = app_state.settings.lock().map_err(|e| e.to_string())?;
    guard.typing_delay_ms = clamped;
    save_settings(&base, &guard)?;
    Ok(clamped)
}

#[tauri::command]
async fn test_cli(
    cli_path: String,
    app_state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    let state = Arc::clone(&app_state);
    tauri::async_runtime::spawn_blocking(move || state.agy.check_health(&cli_path))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_initial_mode(app_state: State<'_, Arc<AppState>>) -> String {
    app_state
        .current_mode
        .lock()
        .map(|m| m.clone())
        .unwrap_or_else(|_| "popup".to_string())
}

fn spawn_hotkey_capture(handle: AppHandle, base: PathBuf, capture_mode: CaptureMode) {
    std::thread::spawn(move || {
        let dbeaver_focused = is_dbeaver_active_or_previous();
        let win = handle.get_webview_window("main");
        let was_visible = win
            .as_ref()
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(false);
        if was_visible {
            if let Some(ref w) = win {
                let _ = w.hide();
            }
            std::thread::sleep(Duration::from_millis(120));
        }

        let staging_cwd = base.join("cli-cwd").join("_staging");
        let Ok(shot_path) = make_screenshot_path(&staging_cwd) else {
            if let Some(ref w) = win {
                let _ = w.show();
                let _ = w.emit("agy-shot-error", "Không tạo được đường dẫn lưu ảnh.");
            }
            return;
        };

        let mode_str = match capture_mode {
            CaptureMode::Region => "region",
            CaptureMode::Full => "full",
        };

        match capture_screenshot(capture_mode, &shot_path) {
            Ok(()) => {
                if let Some(ref w) = win {
                    let _ = w.show();
                    let _ = w.set_focus();
                    let _ = w.emit(
                        "agy-shot-captured",
                        json!({
                            "imagePath": shot_path.to_string_lossy().to_string(),
                            "dbeaverFocused": dbeaver_focused,
                            "mode": mode_str,
                        }),
                    );
                }
            }
            Err(CaptureError::Cancelled) => {
                // Silent cancel: do not flash the floating bar
            }
            Err(CaptureError::Failed(msg)) => {
                if let Some(ref w) = win {
                    let _ = w.show();
                    let _ = w.set_focus();
                    let _ = w.emit("agy-shot-error", msg);
                }
            }
        }
    });
}

#[cfg(windows)]
fn register_windows_hotkeys(app: &AppHandle) {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let _ = app.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    for (combo, cmd) in [
        ("Ctrl+Alt+1", "popup"),
        ("Ctrl+Alt+2", "ghost"),
        ("Ctrl+Alt+3", "invisible"),
    ] {
        let handle = app.clone();
        let cmd = cmd.to_string();
        // Ignore errors (e.g. combo already taken by another app).
        let _ = app
            .global_shortcut()
            .on_shortcut(combo, move |_, _, ev| {
                if ev.state() == ShortcutState::Pressed {
                    apply_mode(&handle, &cmd);
                }
            });
    }
}

/// Toggle/switch the main window mode (shared by ctl listener and hotkeys).
fn apply_mode(handle: &AppHandle, req_cmd: &str) {
    let Some(win) = handle.get_webview_window("main") else { return };
    let Some(state) = handle.try_state::<Arc<AppState>>() else { return };
    let visible = win.is_visible().unwrap_or(true);
    let mut mode_guard = state.current_mode.lock().unwrap();
    if visible && *mode_guard == req_cmd {
        let _ = win.hide();
    } else {
        *mode_guard = req_cmd.to_string();
        let _ = win.show();
        let _ = win.set_focus();
        let _ = win.emit("agy-mode", req_cmd.to_string());
    }
}

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--mcp") {
        mcp::run_stdio_server();
        return;
    }
    if args.iter().any(|a| a == "--install-mcp") {
        match mcp::install_mcp_configs() {
            Ok(msg) => println!("{msg}"),
            Err(e) => {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    let base = data_dir();
    let requested_cmd = if args.iter().any(|a| a == "--shot-full") {
        Some("shot-full")
    } else if args.iter().any(|a| a == "--shot") {
        Some("shot")
    } else if args.iter().any(|a| a == "--invisible") {
        Some("invisible")
    } else if args.iter().any(|a| a == "--ghost") {
        Some("ghost")
    } else if args.iter().any(|a| a == "--toggle") {
        Some("popup")
    } else {
        None
    };

    if let Some(cmd) = requested_cmd {
        if single_instance::try_send_command(&base, cmd) {
            return;
        }
    }

    let cold_shot = match requested_cmd {
        Some("shot") => Some(CaptureMode::Region),
        Some("shot-full") => Some(CaptureMode::Full),
        _ => None,
    };
    let initial_mode = match requested_cmd {
        Some("ghost") => "ghost".to_string(),
        _ => "popup".to_string(),
    };

    let initial_settings = load_settings(&base);
    let app_state = Arc::new(AppState {
        registry: AdapterRegistry::with_defaults(),
        agy: AgyClient::default(),
        settings: Mutex::new(initial_settings),
        current_mode: Mutex::new(initial_mode),
    });

    let state_for_ctl = Arc::clone(&app_state);
    let base_for_setup = base.clone();
    tauri::Builder::default()
        .manage(app_state)
        .setup(move |app| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_content_protected(true);
                if cold_shot.is_some() {
                    let _ = win.hide();
                }
            }

            shot::init_shot_windows(app.handle());

            if let Some(cap_mode) = cold_shot {
                shot::spawn_hotkey_shot(app.handle().clone(), base_for_setup.clone(), cap_mode);
            }

            if let Some(ind) = app.get_webview_window("indicator") {
                let _ = ind.set_content_protected(true);
                let _ = ind.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
                #[cfg(windows)]
                {
                    let _ = ind.set_ignore_cursor_events(true);
                }
                position_indicator(&ind);
            }

            #[cfg(windows)]
            register_windows_hotkeys(app.handle());

            let handle = app.handle().clone();
            let base_for_ctl = base_for_setup.clone();
            single_instance::start_ctl_listener(&base_for_setup, move |req_cmd| {
                if req_cmd == "shot" {
                    shot::spawn_hotkey_shot(handle.clone(), base_for_ctl.clone(), CaptureMode::Region);
                    return;
                }
                if req_cmd == "shot-full" {
                    shot::spawn_hotkey_shot(handle.clone(), base_for_ctl.clone(), CaptureMode::Full);
                    return;
                }
                if let Some(win) = handle.get_webview_window("main") {
                    let visible = win.is_visible().unwrap_or(true);
                    let mut mode_guard = state_for_ctl.current_mode.lock().unwrap();
                    if visible && *mode_guard == req_cmd {
                        let _ = win.hide();
                    } else {
                        *mode_guard = req_cmd.clone();
                        let _ = win.show();
                        let _ = win.set_focus();
                        let _ = win.emit("agy-mode", req_cmd);
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_targets,
            poll_target_context,
            send_prompt,
            capture_and_send_screenshot,
            send_captured_screenshot,
            cancel_request,
            reset_session,
            set_selected_tables,
            set_delivery_mode,
            set_insert_mode,
            set_output_route,
            set_provider,
            set_api_key,
            set_base_url,
            install_mcp_for_desktop_apps,
            set_model,
            set_typing_speed,
            test_cli,
            get_initial_mode,
            set_theme_config,
            shot::present_shot_answer,
            shot::hide_shot_answer
        ])
        .run(tauri::generate_context!())
        .expect("error while running Antigravity Float");
}
