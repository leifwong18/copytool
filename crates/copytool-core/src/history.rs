use crate::config::ConfigStore;
use crate::models::{ColorMode, DuplexMode, NUpMode};
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub file_name: String,
    pub source_path: String,
    pub sha256: String,
    pub printer_name: String,
    pub page_count: usize,
    pub copies: u32,
    pub color_mode: ColorMode,
    pub duplex: DuplexMode,
    pub n_up: NUpMode,
    pub status: String,
    pub error_message: Option<String>,
    pub printed_at: DateTime<Utc>,
}

pub struct HistoryStore {
    path: PathBuf,
    max_entries: usize,
}

impl HistoryStore {
    pub fn default_store() -> Self {
        Self {
            path: ConfigStore::data_dir().join("history.json"),
            max_entries: 100,
        }
    }

    pub fn load(&self) -> Vec<HistoryEntry> {
        if let Ok(raw) = fs::read_to_string(&self.path) {
            if let Ok(list) = serde_json::from_str::<Vec<HistoryEntry>>(&raw) {
                return list;
            }
        }
        Vec::new()
    }

    pub fn push(&self, entry: HistoryEntry) -> Result<Vec<HistoryEntry>> {
        let mut items = self.load();
        items.insert(0, entry);
        items.truncate(self.max_entries);
        self.save(&items)?;
        Ok(items)
    }

    pub fn clear(&self) -> Result<()> {
        self.save(&[])
    }

    fn save(&self, items: &[HistoryEntry]) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(items)?;
        fs::write(&self.path, json)?;
        Ok(())
    }
}
