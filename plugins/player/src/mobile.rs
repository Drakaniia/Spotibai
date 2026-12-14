use std::sync::Mutex;

#[cfg(target_os = "android")]
use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tauri::{
    AppHandle, Runtime,
    ipc::{Channel, InvokeResponseBody},
    plugin::{PluginApi, PluginHandle},
};

use crate::{
    LevelSlice, LoadAndPlayRequest, NavigationRequest, PlayerEvent, PlayerStatus, SeekRequest,
};

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "com.spotibai.player";

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_spotibai_player);

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> crate::Result<Player<R>> {
    #[cfg(target_os = "android")]
    let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "PlayerPlugin")?;
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_spotibai_player)?;
    Ok(Player {
        handle,
        event_channel: Mutex::new(None),
    })
}

#[derive(Serialize)]
struct RegisterListenerArgs {
    channel: Channel<serde_json::Value>,
}

#[cfg(target_os = "android")]
#[derive(Deserialize)]
struct TakeLevelsResponse {
    #[serde(default)]
    slices: Vec<LevelSlice>,
}

pub struct Player<R: Runtime> {
    handle: PluginHandle<R>,
    event_channel: Mutex<Option<Channel<serde_json::Value>>>,
}

impl<R: Runtime> Player<R> {
    pub async fn register_event_handler<F>(&self, handler: F) -> crate::Result<()>
    where
        F: Fn(PlayerEvent) + Send + Sync + 'static,
    {
        let channel = Channel::new(move |body| {
            if let InvokeResponseBody::Json(raw) = body {
                if let Ok(event) = serde_json::from_str::<PlayerEvent>(&raw) {
                    handler(event);
                }
            }
            Ok(())
        });
        let args = RegisterListenerArgs {
            channel: channel.clone(),
        };
        if let Ok(mut slot) = self.event_channel.lock() {
            *slot = Some(channel);
        }
        let _: serde_json::Value = self
            .handle
            .run_mobile_plugin_async("setEventChannel", args)
            .await?;
        Ok(())
    }

    pub async fn load_and_play(&self, payload: LoadAndPlayRequest) -> crate::Result<PlayerStatus> {
        self.handle
            .run_mobile_plugin_async("loadAndPlay", payload)
            .await
            .map_err(Into::into)
    }

    pub async fn pause(&self) -> crate::Result<PlayerStatus> {
        self.handle
            .run_mobile_plugin_async("pause", ())
            .await
            .map_err(Into::into)
    }

    pub async fn resume(&self) -> crate::Result<PlayerStatus> {
        self.handle
            .run_mobile_plugin_async("resume", ())
            .await
            .map_err(Into::into)
    }

    pub async fn seek(&self, payload: SeekRequest) -> crate::Result<PlayerStatus> {
        self.handle
            .run_mobile_plugin_async("seek", payload)
            .await
            .map_err(Into::into)
    }

    pub async fn stop(&self) -> crate::Result<PlayerStatus> {
        self.handle
            .run_mobile_plugin_async("stop", ())
            .await
            .map_err(Into::into)
    }

    pub async fn status(&self) -> crate::Result<PlayerStatus> {
        self.handle
            .run_mobile_plugin_async("status", ())
            .await
            .map_err(Into::into)
    }

    pub async fn set_navigation(&self, payload: NavigationRequest) -> crate::Result<()> {
        let _: serde_json::Value = self
            .handle
            .run_mobile_plugin_async("setNavigation", payload)
            .await?;
        Ok(())
    }

    pub async fn take_levels(&self) -> crate::Result<Vec<LevelSlice>> {
        #[cfg(target_os = "android")]
        {
            let res: TakeLevelsResponse = self
                .handle
                .run_mobile_plugin_async("takeLevels", ())
                .await?;
            Ok(res.slices)
        }
        #[cfg(not(target_os = "android"))]
        Ok(Vec::new())
    }
}
