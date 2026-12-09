use crate::adapters::dbeaver::DBeaverAdapter;
use crate::adapters::TargetAdapter;
use crate::state::{DeliveryMode, InsertMode};
use serde_json::{json, Value};
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

/// Run a headless JSON-RPC 2.0 MCP (Model Context Protocol) server over stdio.
/// Allows Claude Desktop, Antigravity Desktop, Cursor, Windsurf, etc. to read
/// live DBeaver schema/context and write SQL directly into DBeaver.
pub fn run_stdio_server() {
    let adapter = DBeaverAdapter::new();
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(resp) = handle_jsonrpc(&adapter, &req) {
            if let Ok(text) = serde_json::to_string(&resp) {
                let _ = writeln!(out, "{text}");
                let _ = out.flush();
            }
        }
    }
}

pub fn handle_jsonrpc(adapter: &dyn TargetAdapter, req: &Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");

    // Notifications (no id) do not get a response
    if id.is_none() && method.starts_with("notifications/") {
        return None;
    }

    let id_val = id.unwrap_or(Value::Null);
    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "dbeaver-ai-float",
                    "version": "1.0.0"
                }
            }
        })),
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": {}
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": {
                "tools": [
                    {
                        "name": "dbeaver_get_context",
                        "description": "Get active DBeaver SQL Editor connection, dialect, table list, and highlighted SQL.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {}
                        }
                    },
                    {
                        "name": "dbeaver_get_schema",
                        "description": "Extract compact table/column/PK/FK schema from the active DBeaver connection.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "tables": {
                                    "type": "array",
                                    "items": { "type": "string" },
                                    "description": "Optional list of table names to include (empty = auto up to 60 tables)."
                                }
                            }
                        }
                    },
                    {
                        "name": "dbeaver_write_sql",
                        "description": "Write SQL (or -- comments) directly into the active DBeaver SQL Editor without executing it.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "content": { "type": "string", "description": "Pure SQL statement(s) or SQL comments to write." },
                                "mode": { "type": "string", "enum": ["APPEND", "REPLACE"], "default": "APPEND" },
                                "delivery": { "type": "string", "enum": ["GUIDED", "AUTOTYPE"], "default": "AUTOTYPE" },
                                "delay_ms": { "type": "integer", "default": 68 }
                            },
                            "required": ["content"]
                        }
                    },
                    {
                        "name": "dbeaver_cancel_typing",
                        "description": "Cancel active Guided Typing or Slow Auto-Type in DBeaver.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {}
                        }
                    }
                ]
            }
        })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let tool_name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let (is_error, text) = execute_tool(adapter, tool_name, &args);
            Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {
                    "isError": is_error,
                    "content": [{ "type": "text", "text": text }]
                }
            }))
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {method}")
            }
        })),
    }
}

fn execute_tool(adapter: &dyn TargetAdapter, name: &str, args: &Value) -> (bool, String) {
    match name {
        "dbeaver_get_context" => {
            let ctx = adapter.poll_context();
            match serde_json::to_string_pretty(&ctx) {
                Ok(s) => (false, s),
                Err(e) => (true, e.to_string()),
            }
        }
        "dbeaver_get_schema" => {
            let tables: Vec<String> = args
                .get("tables")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            match adapter.fetch_schema(&tables) {
                Ok(schema) => match serde_json::to_string_pretty(&schema) {
                    Ok(s) => (false, s),
                    Err(e) => (true, e.to_string()),
                },
                Err(e) => (true, e),
            }
        }
        "dbeaver_write_sql" => {
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            if content.trim().is_empty() {
                return (true, "Missing required 'content' argument.".to_string());
            }
            let mode = match args.get("mode").and_then(|v| v.as_str()).unwrap_or("APPEND") {
                "REPLACE" | "replace" => InsertMode::Replace,
                _ => InsertMode::Append,
            };
            let delivery = match args.get("delivery").and_then(|v| v.as_str()).unwrap_or("AUTOTYPE") {
                "GUIDED" | "guided" => DeliveryMode::Guided,
                _ => DeliveryMode::AutoType,
            };
            let delay_ms = args.get("delay_ms").and_then(|v| v.as_u64()).unwrap_or(68);
            match adapter.apply_output(content, mode, delivery, delay_ms) {
                Ok(()) => (false, "OK: SQL delivered to DBeaver SQL Editor.".to_string()),
                Err(e) => (true, e),
            }
        }
        "dbeaver_cancel_typing" => match adapter.cancel_delivery() {
            Ok(()) => (false, "OK: Cancelled active typing delivery.".to_string()),
            Err(e) => (true, e),
        },
        _ => (true, format!("Unknown tool: {name}")),
    }
}

pub fn resolve_self_command() -> String {
    #[cfg(not(windows))]
    {
        if let Some(home) = dirs::home_dir() {
            let launcher = home.join(".local").join("bin").join("agy-float");
            if launcher.is_file() {
                return launcher.to_string_lossy().to_string();
            }
        }
    }
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "antigravity-float".to_string())
}

pub fn merge_mcp_config_json(existing: Option<&str>, command: &str) -> Result<String, String> {
    let mut root: Value = match existing {
        Some(raw) if !raw.trim().is_empty() => {
            serde_json::from_str(raw).unwrap_or_else(|_| json!({}))
        }
        _ => json!({}),
    };
    if !root.is_object() {
        root = json!({});
    }
    let obj = root.as_object_mut().unwrap();
    if !obj.contains_key("mcpServers") || !obj["mcpServers"].is_object() {
        obj.insert("mcpServers".to_string(), json!({}));
    }
    if let Some(servers) = obj.get_mut("mcpServers").and_then(|v| v.as_object_mut()) {
        servers.insert(
            "dbeaver-ai-float".to_string(),
            json!({
                "command": command,
                "args": ["--mcp"]
            }),
        );
    }
    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

fn write_mcp_file_safe(path: &Path, command: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    }
    let existing = fs::read_to_string(path).ok();
    if let Some(ref orig) = existing {
        let bak = path.with_extension("dbeaver-ai-float.bak.json");
        let _ = fs::write(bak, orig);
    }
    let merged = merge_mcp_config_json(existing.as_deref(), command)?;
    fs::write(path, merged).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

/// Safely installs `dbeaver-ai-float` MCP server into Antigravity Desktop/IDE and Claude Desktop.
pub fn install_mcp_configs() -> Result<String, String> {
    let command = resolve_self_command();
    let mut updated: Vec<String> = Vec::new();

    if let Some(home) = dirs::home_dir() {
        let agy_mcp = home.join(".gemini").join("config").join("mcp_config.json");
        if agy_mcp.parent().map(|p| p.exists()).unwrap_or(false) || agy_mcp.exists() {
            write_mcp_file_safe(&agy_mcp, &command)?;
            updated.push(format!("Antigravity ({})", agy_mcp.display()));
        }
    }

    let claude_path: Option<PathBuf> = {
        #[cfg(windows)]
        {
            dirs::config_dir().map(|d| d.join("Claude").join("claude_desktop_config.json"))
        }
        #[cfg(target_os = "macos")]
        {
            dirs::config_dir().map(|d| d.join("Claude").join("claude_desktop_config.json"))
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            dirs::config_dir().map(|d| d.join("Claude").join("claude_desktop_config.json"))
        }
    };

    if let Some(cp) = claude_path {
        if cp.parent().map(|p| p.exists()).unwrap_or(false) || cp.exists() {
            write_mcp_file_safe(&cp, &command)?;
            updated.push(format!("Claude Desktop ({})", cp.display()));
        }
    }

    if updated.is_empty() {
        Ok(format!(
            "Chưa thấy thư mục Antigravity/Claude Desktop. Thêm thủ công: command=\"{command}\", args=[\"--mcp\"]"
        ))
    } else {
        Ok(format!(
            "Đã cài MCP `dbeaver-ai-float` cho: {}. Hãy khởi động lại app Desktop.",
            updated.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_and_tools_list_work() {
        let adapter = DBeaverAdapter::new();
        let init_req = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}});
        let init_resp = handle_jsonrpc(&adapter, &init_req).unwrap();
        assert_eq!(init_resp["result"]["serverInfo"]["name"], "dbeaver-ai-float");

        let list_req = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"});
        let list_resp = handle_jsonrpc(&adapter, &list_req).unwrap();
        let tools = list_resp["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 4);
    }

    #[test]
    fn merge_mcp_preserves_existing_servers() {
        let existing = r#"{"mcpServers":{"other":{"command":"node","args":["a.js"]}}}"#;
        let merged = merge_mcp_config_json(Some(existing), "/usr/local/bin/agy-float").unwrap();
        let val: Value = serde_json::from_str(&merged).unwrap();
        assert!(val["mcpServers"]["other"].is_object());
        assert_eq!(val["mcpServers"]["dbeaver-ai-float"]["args"][0], "--mcp");
    }
}
