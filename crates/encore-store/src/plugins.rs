use crate::{Store, StoreError};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginStateRecord {
    pub id: String,
    pub enabled: bool,
    pub manifest_sha256: String,
    pub command_sha256: String,
}

impl Store {
    pub fn get_plugin_state(&self, id: &str) -> Result<Option<PluginStateRecord>, StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT id, enabled, manifest_sha256, command_sha256 FROM plugin_state WHERE id = ?1;"
            )?;
            let mut rows = stmt.query(params![id])?;
            if let Some(row) = rows.next()? {
                let enabled_int: i64 = row.get(1)?;
                Ok(Some(PluginStateRecord {
                    id: row.get(0)?,
                    enabled: enabled_int != 0,
                    manifest_sha256: row.get(2)?,
                    command_sha256: row.get(3)?,
                }))
            } else {
                Ok(None)
            }
        })
    }

    pub fn get_all_plugin_states(&self) -> Result<HashMap<String, PluginStateRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, enabled, manifest_sha256, command_sha256 FROM plugin_state;",
            )?;
            let mut rows = stmt.query([])?;
            let mut states = HashMap::new();
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let enabled_int: i64 = row.get(1)?;
                states.insert(
                    id.clone(),
                    PluginStateRecord {
                        id,
                        enabled: enabled_int != 0,
                        manifest_sha256: row.get(2)?,
                        command_sha256: row.get(3)?,
                    },
                );
            }
            Ok(states)
        })
    }

    pub fn set_plugin_state(&self, state: &PluginStateRecord) -> Result<(), StoreError> {
        let state = state.clone();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO plugin_state (id, enabled, manifest_sha256, command_sha256)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                     enabled = excluded.enabled,
                     manifest_sha256 = excluded.manifest_sha256,
                     command_sha256 = excluded.command_sha256;",
                params![
                    state.id,
                    if state.enabled { 1 } else { 0 },
                    state.manifest_sha256,
                    state.command_sha256,
                ],
            )?;
            Ok(())
        })
    }

    pub fn delete_plugin_state(&self, id: &str) -> Result<bool, StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute("DELETE FROM plugin_state WHERE id = ?1;", params![id])?;
            Ok(count > 0)
        })
    }

    pub fn get_plugin_options(
        &self,
        plugin_id: &str,
    ) -> Result<HashMap<String, serde_json::Value>, StoreError> {
        let plugin_id = plugin_id.to_string();
        self.with_conn(move |conn| {
            let mut stmt =
                conn.prepare("SELECT key, value FROM plugin_options WHERE plugin_id = ?1;")?;
            let mut rows = stmt.query(params![plugin_id])?;
            let mut options = HashMap::new();
            while let Some(row) = rows.next()? {
                let key: String = row.get(0)?;
                let val_str: String = row.get(1)?;
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&val_str) {
                    options.insert(key, val);
                }
            }
            Ok(options)
        })
    }

    pub fn set_plugin_option(
        &self,
        plugin_id: &str,
        key: &str,
        value: &serde_json::Value,
    ) -> Result<(), StoreError> {
        let plugin_id = plugin_id.to_string();
        let key = key.to_string();
        let val_str = serde_json::to_string(value)?;
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO plugin_options (plugin_id, key, value)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(plugin_id, key) DO UPDATE SET value = excluded.value;",
                params![plugin_id, key, val_str],
            )?;
            Ok(())
        })
    }

    pub fn set_plugin_options(
        &self,
        plugin_id: &str,
        options: &HashMap<String, serde_json::Value>,
    ) -> Result<(), StoreError> {
        let plugin_id = plugin_id.to_string();
        let options = options.clone();
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            {
                let mut stmt = tx.prepare(
                    "INSERT INTO plugin_options (plugin_id, key, value)
                     VALUES (?1, ?2, ?3)
                     ON CONFLICT(plugin_id, key) DO UPDATE SET value = excluded.value;",
                )?;
                for (k, v) in options {
                    let val_str = serde_json::to_string(&v).map_err(StoreError::Json)?;
                    stmt.execute(params![plugin_id, k, val_str])?;
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn delete_plugin_options(&self, plugin_id: &str) -> Result<bool, StoreError> {
        let plugin_id = plugin_id.to_string();
        self.with_conn(move |conn| {
            let count = conn.execute(
                "DELETE FROM plugin_options WHERE plugin_id = ?1;",
                params![plugin_id],
            )?;
            Ok(count > 0)
        })
    }

    pub fn delete_plugin_records(&self, id: &str) -> Result<(), StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            tx.execute("DELETE FROM plugin_state WHERE id = ?1;", params![id])?;
            tx.execute(
                "DELETE FROM plugin_options WHERE plugin_id = ?1;",
                params![id],
            )?;
            tx.commit()?;
            Ok(())
        })
    }
}
