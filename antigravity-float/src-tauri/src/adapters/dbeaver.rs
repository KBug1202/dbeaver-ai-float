use super::{SchemaPayload, TargetAdapter, TargetContext};
use crate::state::{data_dir, DeliveryMode, InsertMode};
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::time::Duration;

const BRIDGE_FILE: &str = "dbeaver-bridge.json";

#[derive(Debug, Deserialize)]
struct BridgeInfo {
    port: u16,
    token: String,
}

pub struct DBeaverAdapter {
    agent: ureq::Agent,
}

impl DBeaverAdapter {
    pub fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_millis(800))
            .timeout_read(Duration::from_secs(15))
            .timeout_write(Duration::from_secs(5))
            .build();
        Self { agent }
    }

    fn load_bridge(&self) -> Option<BridgeInfo> {
        let path = data_dir().join(BRIDGE_FILE);
        let raw = fs::read_to_string(path).ok()?;
        serde_json::from_str::<BridgeInfo>(&raw).ok()
    }

    fn offline_context(&self, hint: &str) -> TargetContext {
        TargetContext {
            target_id: self.id().to_string(),
            bridge_online: false,
            has_editor: false,
            connection_id: "default".to_string(),
            connection_name: "DBeaver chưa chạy".to_string(),
            dialect: "SQL".to_string(),
            connected: false,
            selected_sql: String::new(),
            tables: Vec::new(),
            table_count: 0,
            status_hint: hint.to_string(),
            theme: None,
        }
    }
}

impl TargetAdapter for DBeaverAdapter {
    fn id(&self) -> &'static str {
        "dbeaver"
    }

    fn display_name(&self) -> &'static str {
        "DBeaver"
    }

    fn poll_context(&self) -> TargetContext {
        let Some(bridge) = self.load_bridge() else {
            return self.offline_context("Đang chờ mở DBeaver...");
        };
        let url = format!("http://127.0.0.1:{}/context", bridge.port);
        let resp = match self
            .agent
            .get(&url)
            .set("X-Bridge-Token", &bridge.token)
            .call()
        {
            Ok(r) => r,
            Err(_) => return self.offline_context("Đang chờ mở DBeaver..."),
        };

        let Ok(val) = resp.into_json::<Value>() else {
            return self.offline_context("Không đọc được phản hồi từ DBeaver Bridge");
        };

        let has_editor = val.get("hasEditor").and_then(|v| v.as_bool()).unwrap_or(false);
        let connection_id = val
            .get("connectionId")
            .and_then(|v| v.as_str())
            .unwrap_or("default")
            .to_string();
        let connection_name = val
            .get("connectionName")
            .and_then(|v| v.as_str())
            .unwrap_or("Chưa mở SQL Editor")
            .to_string();
        let dialect = val
            .get("dialect")
            .and_then(|v| v.as_str())
            .unwrap_or("SQL")
            .to_string();
        let connected = val.get("connected").and_then(|v| v.as_bool()).unwrap_or(false);
        let selected_sql = val
            .get("selectedSql")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let tables: Vec<String> = val
            .get("tables")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let table_count = tables.len();

        let status_hint = if !has_editor {
            "Hãy mở 1 tab SQL Script trong DBeaver".to_string()
        } else if !connected {
            format!("Chưa kết nối DB ({connection_name}) — vẫn có thể hỏi SQL")
        } else {
            format!("Sẵn sàng | {dialect}")
        };

        TargetContext {
            target_id: self.id().to_string(),
            bridge_online: true,
            has_editor,
            connection_id,
            connection_name,
            dialect,
            connected,
            selected_sql,
            tables,
            table_count,
            status_hint,
            theme: val
                .get("theme")
                .and_then(|t| serde_json::from_value::<crate::state::ThemePalette>(t.clone()).ok()),
        }
    }

    fn fetch_schema(&self, selected_tables: &[String]) -> Result<SchemaPayload, String> {
        let bridge = self
            .load_bridge()
            .ok_or_else(|| "DBeaver chưa chạy hoặc chưa nạp plugin cầu nối.".to_string())?;
        let url = format!("http://127.0.0.1:{}/schema", bridge.port);
        let resp = self
            .agent
            .post(&url)
            .set("X-Bridge-Token", &bridge.token)
            .send_json(json!({ "selectedTables": selected_tables }))
            .map_err(|e| format!("Không kết nối được DBeaver Bridge: {e}"))?;

        let val = resp
            .into_json::<Value>()
            .map_err(|e| format!("Phản hồi schema không hợp lệ: {e}"))?;

        let tables: Vec<String> = val
            .get("tables")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        Ok(SchemaPayload {
            connection_id: val
                .get("connectionId")
                .and_then(|v| v.as_str())
                .unwrap_or("default")
                .to_string(),
            connection_name: val
                .get("connectionName")
                .and_then(|v| v.as_str())
                .unwrap_or("Default")
                .to_string(),
            dialect: val
                .get("dialect")
                .and_then(|v| v.as_str())
                .unwrap_or("MySQL")
                .to_string(),
            connected: val.get("connected").and_then(|v| v.as_bool()).unwrap_or(false),
            schema_text: val
                .get("schemaText")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            schema_digest: val
                .get("schemaDigest")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            included_count: val.get("includedCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
            total_count: val.get("totalCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
            tables,
        })
    }

    fn apply_output(
        &self,
        content: &str,
        mode: InsertMode,
        delivery: DeliveryMode,
        delay_ms: u64,
    ) -> Result<(), String> {
        let bridge = self
            .load_bridge()
            .ok_or_else(|| "DBeaver chưa chạy hoặc chưa nạp plugin cầu nối.".to_string())?;
        let url = format!("http://127.0.0.1:{}/write", bridge.port);
        let mode_str = match mode {
            InsertMode::Append => "APPEND",
            InsertMode::Replace => "REPLACE",
        };
        let delivery_str = match delivery {
            DeliveryMode::Guided => "GUIDED",
            DeliveryMode::AutoType => "AUTOTYPE",
        };
        let resp = self
            .agent
            .post(&url)
            .set("X-Bridge-Token", &bridge.token)
            .send_json(json!({
                "content": content,
                "mode": mode_str,
                "delivery": delivery_str,
                "delayMs": delay_ms
            }))
            .map_err(|e| format!("Không ghi được vào DBeaver: {e}"))?;

        let val = resp
            .into_json::<Value>()
            .map_err(|e| format!("Phản hồi ghi DBeaver không hợp lệ: {e}"))?;

        if val.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            Ok(())
        } else {
            let err = val
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("Lỗi không xác định khi ghi vào DBeaver");
            Err(err.to_string())
        }
    }

    fn cancel_delivery(&self) -> Result<(), String> {
        let Some(bridge) = self.load_bridge() else {
            return Ok(());
        };
        let url = format!("http://127.0.0.1:{}/cancel", bridge.port);
        let _ = self
            .agent
            .post(&url)
            .set("X-Bridge-Token", &bridge.token)
            .send_json(json!({}));
        Ok(())
    }
}
