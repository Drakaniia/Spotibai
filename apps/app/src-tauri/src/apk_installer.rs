//! Android self-update: downloads a release APK into the cache dir, then asks the
//! Kotlin `InstallerPlugin` to open the system package installer on it.

use tauri::{
    AppHandle, Emitter, Manager, Runtime,
    plugin::{Builder, PluginHandle, TauriPlugin},
};
use tokio::io::AsyncWriteExt;

const PLUGIN_IDENTIFIER: &str = "com.spotibai.app";
const PROGRESS_EVENT: &str = "apk-installer://progress";
/// Only this project's release assets may be installed.
const RELEASE_PREFIX: &str = "https://github.com/Drakaniia/Spotibai/releases/download/";

struct Installer<R: Runtime>(PluginHandle<R>);

#[derive(serde::Serialize)]
struct InstallRequest {
    path: String,
}

#[tauri::command]
async fn download_and_install<R: Runtime>(app: AppHandle<R>, url: String) -> Result<(), String> {
    if !url.starts_with(RELEASE_PREFIX) {
        return Err("update url is not a Spotibai release asset".into());
    }
    let dir = app
        .path()
        .cache_dir()
        .map_err(|e| e.to_string())?
        .join("updates");
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let path = dir.join("update.apk");

    let mut resp = reqwest::get(&url)
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("download failed: {e}"))?;
    let total = resp.content_length().filter(|t| *t > 0);
    let mut file = tokio::fs::File::create(&path).await.map_err(|e| e.to_string())?;
    let (mut received, mut last_pct) = (0u64, 0u64);
    while let Some(chunk) = resp.chunk().await.map_err(|e| format!("download failed: {e}"))? {
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        received += chunk.len() as u64;
        if let Some(total) = total {
            let pct = (received * 100 / total).min(100);
            if pct != last_pct {
                last_pct = pct;
                let _ = app.emit(PROGRESS_EVENT, pct);
            }
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    let _ = app.emit(PROGRESS_EVENT, 100u64);

    let _: serde_json::Value = app
        .state::<Installer<R>>()
        .0
        .run_mobile_plugin_async("install", InstallRequest { path: path.to_string_lossy().into_owned() })
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("apk-installer")
        .invoke_handler(tauri::generate_handler![download_and_install])
        .setup(|app, api| {
            let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "InstallerPlugin")?;
            app.manage(Installer(handle));
            Ok(())
        })
        .build()
}
