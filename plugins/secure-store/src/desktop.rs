use std::collections::HashMap;
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use tauri::{AppHandle, Runtime, plugin::PluginApi};

#[derive(Default)]
struct MemoryStore {
    entries: Mutex<HashMap<String, String>>,
}

impl MemoryStore {
    fn get(&self, key: &str) -> crate::Result<Option<String>> {
        let guard = self.entries.lock().map_err(|_| crate::Error::Poisoned)?;
        Ok(guard.get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> crate::Result<()> {
        let mut guard = self.entries.lock().map_err(|_| crate::Error::Poisoned)?;
        guard.insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn delete(&self, key: &str) -> crate::Result<()> {
        let mut guard = self.entries.lock().map_err(|_| crate::Error::Poisoned)?;
        guard.remove(key);
        Ok(())
    }
}

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<SecureStore<R>> {
    Ok(SecureStore {
        _app: app.clone(),
        // shortcut: desktop is a dev target only (SPEC §2); secrets stay in memory and are never written to plain files (SPEC §6.3), upgrade to OS keyring if desktop ships in Phase 2.
        inner: MemoryStore::default(),
    })
}

pub struct SecureStore<R: Runtime> {
    _app: AppHandle<R>,
    inner: MemoryStore,
}

impl<R: Runtime> SecureStore<R> {
    pub async fn get(&self, key: &str) -> crate::Result<Option<String>> {
        self.inner.get(key)
    }

    pub async fn set(&self, key: &str, value: &str) -> crate::Result<()> {
        self.inner.set(key, value)
    }

    pub async fn delete(&self, key: &str) -> crate::Result<()> {
        self.inner.delete(key)
    }

    pub async fn clear_webview_cookies(&self) -> crate::Result<()> {
        Ok(())
    }

    pub async fn get_webview_cookie(&self, _url: &str) -> crate::Result<Option<String>> {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_roundtrips_and_deletes() {
        let store = MemoryStore::default();
        assert_eq!(store.get("k").unwrap(), None);
        store.set("k", "secret").unwrap();
        assert_eq!(store.get("k").unwrap().as_deref(), Some("secret"));
        store.delete("k").unwrap();
        assert_eq!(store.get("k").unwrap(), None);
    }
}
