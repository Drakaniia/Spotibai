use serde::de::DeserializeOwned;
use tauri::{
    AppHandle, Runtime,
    plugin::{PluginApi, PluginHandle},
};

use crate::models::{KeyRequest, SetRequest, UrlRequest, ValueResponse};

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "com.spotibai.securestore";

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_spotibai_secure_store);

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> crate::Result<SecureStore<R>> {
    #[cfg(target_os = "android")]
    let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "SecureStorePlugin")?;
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_spotibai_secure_store)?;
    Ok(SecureStore { handle })
}

pub struct SecureStore<R: Runtime> {
    handle: PluginHandle<R>,
}

impl<R: Runtime> SecureStore<R> {
    pub async fn get(&self, key: &str) -> crate::Result<Option<String>> {
        let resp: ValueResponse = self
            .handle
            .run_mobile_plugin_async(
                "get",
                KeyRequest {
                    key: key.to_string(),
                },
            )
            .await?;
        Ok(resp.value)
    }

    pub async fn set(&self, key: &str, value: &str) -> crate::Result<()> {
        let _: serde_json::Value = self
            .handle
            .run_mobile_plugin_async(
                "set",
                SetRequest {
                    key: key.to_string(),
                    value: value.to_string(),
                },
            )
            .await?;
        Ok(())
    }

    pub async fn delete(&self, key: &str) -> crate::Result<()> {
        let _: serde_json::Value = self
            .handle
            .run_mobile_plugin_async(
                "delete",
                KeyRequest {
                    key: key.to_string(),
                },
            )
            .await?;
        Ok(())
    }

    pub async fn clear_webview_cookies(&self) -> crate::Result<()> {
        let _: serde_json::Value = self
            .handle
            .run_mobile_plugin_async("clearWebviewCookies", ())
            .await?;
        Ok(())
    }

    pub async fn get_webview_cookie(&self, url: &str) -> crate::Result<Option<String>> {
        let resp: ValueResponse = self
            .handle
            .run_mobile_plugin_async(
                "getWebviewCookie",
                UrlRequest {
                    url: url.to_string(),
                },
            )
            .await?;
        Ok(resp.value)
    }
}
