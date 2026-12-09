use crate::state::{ChatSettings, Turn};
use serde_json::{json, Value};
use std::time::Duration;

const GEMINI_API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta/models";

pub fn resolve_api_key(settings: &ChatSettings) -> Option<String> {
    let configured = settings.api_key.trim();
    if !configured.is_empty() {
        return Some(configured.to_string());
    }
    std::env::var("GEMINI_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn build_request_body(
    system_instruction: &str,
    turns: &[Turn],
    current_user_msg: &str,
) -> Value {
    let mut contents: Vec<Value> = Vec::with_capacity(turns.len() * 2 + 1);
    for t in turns {
        if !t.prompt.trim().is_empty() {
            contents.push(json!({
                "role": "user",
                "parts": [{ "text": t.prompt }]
            }));
        }
        if !t.response.trim().is_empty() {
            contents.push(json!({
                "role": "model",
                "parts": [{ "text": t.response }]
            }));
        }
    }
    contents.push(json!({
        "role": "user",
        "parts": [{ "text": current_user_msg }]
    }));

    json!({
        "system_instruction": {
            "parts": [{ "text": system_instruction }]
        },
        "contents": contents,
        "generationConfig": {
            "temperature": 0.1
        }
    })
}

pub fn parse_response_json(val: &Value) -> Result<String, String> {
    if let Some(err_msg) = val
        .get("error")
        .and_then(|e| e.get("message"))
        .and_then(|m| m.as_str())
    {
        return Err(format!("Gemini API lỗi: {err_msg}"));
    }

    let parts = val
        .get("candidates")
        .and_then(|c| c.as_array())
        .and_then(|arr| arr.first())
        .and_then(|cand| cand.get("content"))
        .and_then(|content| content.get("parts"))
        .and_then(|p| p.as_array());

    if let Some(parts_arr) = parts {
        let mut combined = String::new();
        for part in parts_arr {
            if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                combined.push_str(text);
            }
        }
        if !combined.trim().is_empty() {
            return Ok(combined);
        }
    }

    Err("Gemini API không trả về nội dung.".to_string())
}

pub fn send_prompt(
    settings: &ChatSettings,
    system_instruction: &str,
    turns: &[Turn],
    current_user_msg: &str,
) -> Result<String, String> {
    let api_key = resolve_api_key(settings).ok_or_else(|| {
        "Chưa có Gemini API Key — gõ `/apikey` để nhập API Key (hoặc `/provider agy`).".to_string()
    })?;

    let model = if settings.gemini_model.trim().is_empty() {
        "gemini-2.5-flash"
    } else {
        settings.gemini_model.trim()
    };

    let url = format!("{GEMINI_API_BASE}/{model}:generateContent");
    let body = build_request_body(system_instruction, turns, current_user_msg);

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(settings.timeout_seconds.max(15)))
        .timeout_write(Duration::from_secs(15))
        .build();

    let resp = agent
        .post(&url)
        .set("x-goog-api-key", &api_key)
        .set("Content-Type", "application/json")
        .send_json(body);

    match resp {
        Ok(ok_resp) => {
            let val = ok_resp
                .into_json::<Value>()
                .map_err(|e| format!("Phản hồi Gemini API không hợp lệ: {e}"))?;
            parse_response_json(&val)
        }
        Err(ureq::Error::Status(code, err_resp)) => {
            let detail = err_resp.into_string().unwrap_or_default();
            if let Ok(val) = serde_json::from_str::<Value>(&detail) {
                if let Err(parsed_err) = parse_response_json(&val) {
                    return Err(format!("HTTP {code} — {parsed_err}"));
                }
            }
            match code {
                400 | 401 | 403 => Err(format!(
                    "API Key không hợp lệ hoặc không có quyền (HTTP {code}). Gõ `/apikey` để kiểm tra lại."
                )),
                429 => Err("Gemini API hết hạn mức / bị giới hạn tốc độ (HTTP 429).".to_string()),
                _ => Err(format!("Gemini API lỗi HTTP {code}.")),
            }
        }
        Err(ureq::Error::Transport(t)) => Err(format!("Lỗi kết nối Gemini API: {t}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_multiturn_payload_and_parses_response() {
        let turns = vec![Turn {
            prompt: "lấy 5 user".to_string(),
            response: "SELECT * FROM users LIMIT 5;".to_string(),
        }];
        let body = build_request_body("Only SQL", &turns, "thêm điều kiện active = 1");
        let contents = body.get("contents").and_then(|c| c.as_array()).unwrap();
        assert_eq!(contents.len(), 3);
        assert_eq!(contents[0]["role"], "user");
        assert_eq!(contents[1]["role"], "model");
        assert_eq!(contents[2]["role"], "user");

        let ok_json = json!({
            "candidates": [{
                "content": {
                    "parts": [{ "text": "SELECT * FROM users WHERE active = 1 LIMIT 5;" }]
                }
            }]
        });
        assert_eq!(
            parse_response_json(&ok_json).unwrap(),
            "SELECT * FROM users WHERE active = 1 LIMIT 5;"
        );

        let err_json = json!({ "error": { "message": "API key not valid." } });
        assert!(parse_response_json(&err_json)
            .unwrap_err()
            .contains("API key not valid"));
    }
}
