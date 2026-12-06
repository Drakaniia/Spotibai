use serde::de::DeserializeOwned;
use tauri::{AppHandle, Runtime, plugin::PluginApi};

const SERVICE: &str = "spotibai";
// Windows Credential Manager caps a blob at 2560 bytes; cookie headers are longer, so values are split.
const CHUNK_CHARS: usize = 500;

fn entry(name: &str) -> crate::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, name).map_err(|e| crate::Error::Keyring(e.to_string()))
}

fn read(name: &str) -> crate::Result<Option<String>> {
    match entry(name)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(crate::Error::Keyring(e.to_string())),
    }
}

fn remove(name: &str) -> crate::Result<()> {
    match entry(name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(crate::Error::Keyring(e.to_string())),
    }
}

/// The main entry holds the chunk count; chunks live under `<key>.<i>`.
fn keyring_get(key: &str) -> crate::Result<Option<String>> {
    let Some(count) = read(key)? else { return Ok(None) };
    let Ok(count) = count.parse::<usize>() else { return Ok(None) };
    let mut out = String::new();
    for i in 0..count {
        match read(&format!("{key}.{i}"))? {
            Some(part) => out.push_str(&part),
            None => return Ok(None),
        }
    }
    Ok(Some(out))
}

fn keyring_set(key: &str, value: &str) -> crate::Result<()> {
    keyring_delete(key)?;
    let chars: Vec<char> = value.chars().collect();
    let chunks: Vec<String> = chars.chunks(CHUNK_CHARS).map(|c| c.iter().collect()).collect();
    for (i, part) in chunks.iter().enumerate() {
        entry(&format!("{key}.{i}"))?
            .set_password(part)
            .map_err(|e| crate::Error::Keyring(e.to_string()))?;
    }
    entry(key)?
        .set_password(&chunks.len().to_string())
        .map_err(|e| crate::Error::Keyring(e.to_string()))
}

fn keyring_delete(key: &str) -> crate::Result<()> {
    if let Some(count) = read(key)?.and_then(|c| c.parse::<usize>().ok()) {
        for i in 0..count {
            remove(&format!("{key}.{i}"))?;
        }
    }
    remove(key)
}

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<SecureStore<R>> {
    Ok(SecureStore {
        _app: app.clone(),
    })
}

pub struct SecureStore<R: Runtime> {
    _app: AppHandle<R>,
}

impl<R: Runtime> SecureStore<R> {
    pub async fn get(&self, key: &str) -> crate::Result<Option<String>> {
        keyring_get(key)
    }

    pub async fn set(&self, key: &str, value: &str) -> crate::Result<()> {
        keyring_set(key, value)
    }

    pub async fn delete(&self, key: &str) -> crate::Result<()> {
        keyring_delete(key)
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
    fn keyring_roundtrips_long_value_and_deletes() {
        let k = "spotibai_test_key";
        let v = "a=b; ".repeat(1000);
        keyring_set(k, &v).unwrap();
        assert_eq!(keyring_get(k).unwrap().as_deref(), Some(v.as_str()));
        keyring_delete(k).unwrap();
        assert_eq!(keyring_get(k).unwrap(), None);
    }
}
