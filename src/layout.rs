//! Only layout preferences are persisted. A page never remembers a target.
use crate::shortcuts::KEYS;
use serde_json::{Value, json};
use synra_plugin_sdk::{Outcome, host};

const KEY: &str = "board.v1";
pub struct Layout {
    pub columns: u8,
    pub order: Vec<usize>,
}

impl Layout {
    pub(crate) fn parse(value: &str) -> Self {
        let data: Value = if value.len() <= 1024 {
            serde_json::from_str(value).unwrap_or_default()
        } else {
            Value::Null
        };
        let columns = match data["columns"].as_u64() {
            Some(n @ 3..=5) => n as u8,
            _ => 3,
        };
        let mut order = Vec::with_capacity(KEYS.len());
        if let Some(ids) = data["order"].as_array() {
            for id in ids {
                if let Some(index) = KEYS.iter().position(|(name, _)| id == name)
                    && !order.contains(&index)
                {
                    order.push(index);
                }
            }
        }
        for index in 0..KEYS.len() {
            if !order.contains(&index) {
                order.push(index);
            }
        }
        Self { columns, order }
    }

    pub fn load() -> Self {
        if host::env_can("storage:local:read")
            && let Outcome::Ok(raw) = host::storage_get(KEY)
        {
            return Self::parse(&raw);
        }
        Self::parse("{}")
    }

    fn encode(&self) -> String {
        let order: Vec<_> = self.order.iter().map(|&i| KEYS[i].0).collect();
        json!({"columns":self.columns,"order":order}).to_string()
    }

    pub fn save(&self) -> bool {
        host::env_can("storage:local:write")
            && matches!(host::storage_set(KEY, &self.encode()), Outcome::Ok(_))
    }

    pub fn move_key(&mut self, key: usize, to: usize) {
        if to < self.order.len()
            && let Some(index) = self.order.iter().position(|&id| id == key)
        {
            self.order.remove(index);
            self.order.insert(to, key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repair_duplicate_or_missing_keys_and_persist_only_layout() {
        let mut layout = Layout::parse(
            r#"{"columns":4,"target":"private","order":["save","invalid","save","copy"]}"#,
        );
        assert_eq!(layout.order.len(), KEYS.len());
        assert_eq!(&layout.order[..2], &[6, 0]);
        layout.move_key(0, 3);
        assert_eq!(layout.order[3], 0);
        let saved = layout.encode();
        assert!(!saved.contains("private"));
        assert_eq!(Layout::parse(&saved).order, layout.order);
        assert_eq!(Layout::parse(&saved).columns, 4);
        assert_eq!(Layout::parse("bad").columns, 3);
        assert_eq!(Layout::parse(r#"{"columns":6}"#).columns, 3);
    }
}
