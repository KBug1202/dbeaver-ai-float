pub mod dbeaver;

use crate::state::{DeliveryMode, InsertMode, ThemePalette};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetDescriptor {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetContext {
    pub target_id: String,
    pub bridge_online: bool,
    pub has_editor: bool,
    pub connection_id: String,
    pub connection_name: String,
    pub dialect: String,
    pub connected: bool,
    pub selected_sql: String,
    pub tables: Vec<String>,
    pub table_count: usize,
    pub status_hint: String,
    #[serde(default)]
    pub theme: Option<ThemePalette>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaPayload {
    pub connection_id: String,
    pub connection_name: String,
    pub dialect: String,
    pub connected: bool,
    pub schema_text: String,
    pub schema_digest: String,
    pub included_count: usize,
    pub total_count: usize,
    pub tables: Vec<String>,
}

/// Extensible adapter trait so future interfaces (VS Code, Browser, Terminal, etc.)
/// can plug into the floating bar without changing UI or core CLI orchestration.
pub trait TargetAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn poll_context(&self) -> TargetContext;
    fn fetch_schema(&self, selected_tables: &[String]) -> Result<SchemaPayload, String>;
    fn apply_output(
        &self,
        content: &str,
        mode: InsertMode,
        delivery: DeliveryMode,
        delay_ms: u64,
    ) -> Result<(), String>;
    fn cancel_delivery(&self) -> Result<(), String>;
}

pub struct AdapterRegistry {
    order: Vec<String>,
    adapters: HashMap<String, Arc<dyn TargetAdapter>>,
}

impl AdapterRegistry {
    pub fn with_defaults() -> Self {
        let mut reg = Self {
            order: Vec::new(),
            adapters: HashMap::new(),
        };
        reg.register(Arc::new(dbeaver::DBeaverAdapter::new()));
        reg
    }

    pub fn register(&mut self, adapter: Arc<dyn TargetAdapter>) {
        let id = adapter.id().to_string();
        if !self.adapters.contains_key(&id) {
            self.order.push(id.clone());
        }
        self.adapters.insert(id, adapter);
    }

    pub fn list(&self) -> Vec<TargetDescriptor> {
        self.order
            .iter()
            .filter_map(|id| self.adapters.get(id))
            .map(|a| TargetDescriptor {
                id: a.id().to_string(),
                name: a.display_name().to_string(),
            })
            .collect()
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn TargetAdapter>> {
        self.adapters.get(id).cloned()
    }
}
