use crate::config::AppConfig;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoreEntry {
    pub id: u64,
    pub timestamp: u64,
    pub context: String,
    pub prompt: String,
    pub reply: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct LoreStore {
    pub entries: Vec<LoreEntry>,
}

impl LoreStore {
    fn path() -> PathBuf {
        AppConfig::data_dir().join("lore.json")
    }

    pub fn load() -> Self {
        let p = Self::path();
        if let Ok(raw) = fs::read_to_string(&p) {
            if let Ok(store) = serde_json::from_str::<Self>(&raw) {
                return store;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(Self::path(), json).map_err(|e| e.to_string())
    }

    pub fn record(&mut self, context: &str, prompt: &str, reply: &str) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let id = self.entries.last().map(|e| e.id + 1).unwrap_or(1);
        self.entries.push(LoreEntry {
            id,
            timestamp: ts,
            context: context.to_string(),
            prompt: prompt.to_string(),
            reply: reply.to_string(),
        });
        if self.entries.len() > 200 {
            let drain = self.entries.len() - 200;
            self.entries.drain(0..drain);
        }
        let _ = self.save();
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        let _ = self.save();
    }

    pub fn recent_summary(&self, limit: usize) -> String {
        if self.entries.is_empty() {
            return String::new();
        }
        let start = self.entries.len().saturating_sub(limit);
        let mut out = String::new();
        for e in &self.entries[start..] {
            out.push_str(&format!("- [{}] User: {} | AYO: {}\n", e.context, trim_short(&e.prompt, 80), trim_short(&e.reply, 120)));
        }
        out
    }

    pub fn format_all(&self) -> String {
        if self.entries.is_empty() {
            return "Lore Web is empty. Ask AYO something (with Incognito off) to store local memory.".to_string();
        }
        let mut out = String::new();
        for e in self.entries.iter().rev().take(50) {
            out.push_str(&format!(
                "#{} [{}]\r\nQ: {}\r\nA: {}\r\n\r\n",
                e.id, e.context, e.prompt, e.reply
            ));
        }
        out
    }
}

fn trim_short(s: &str, max: usize) -> String {
    let flat = s.replace(['\r', '\n'], " ");
    if flat.chars().count() <= max {
        flat
    } else {
        let mut t: String = flat.chars().take(max).collect();
        t.push_str("...");
        t
    }
}
