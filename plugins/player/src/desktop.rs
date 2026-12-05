use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;
use tauri::{AppHandle, Runtime, plugin::PluginApi};

use crate::{
    Error, LoadAndPlayRequest, NavigationRequest, PlayerEvent, PlayerStatus, SeekRequest,
};

type EventCallback = Arc<dyn Fn(PlayerEvent) + Send + Sync>;

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<Player<R>> {
    Ok(Player {
        _app: app.clone(),
        state: Mutex::new(PlayerStatus {
            playback_state: "DESKTOP_STUB".into(),
            ..Default::default()
        }),
        handler: Mutex::new(None),
    })
}

pub struct Player<R: Runtime> {
    _app: AppHandle<R>,
    state: Mutex<PlayerStatus>,
    handler: Mutex<Option<EventCallback>>,
}

impl<R: Runtime> Player<R> {
    fn emit_state(&self, st: &PlayerStatus) {
        if let Some(cb) = self.handler.lock().ok().and_then(|g| g.clone()) {
            cb(PlayerEvent::State {
                is_playing: st.is_playing,
                playback_state: st.playback_state.clone(),
                position_ms: st.position_ms,
                duration_ms: st.duration_ms,
                video_id: st.video_id.clone(),
            });
        }
    }

    pub async fn register_event_handler<F>(&self, handler: F) -> crate::Result<()>
    where
        F: Fn(PlayerEvent) + Send + Sync + 'static,
    {
        if let Ok(mut slot) = self.handler.lock() {
            *slot = Some(Arc::new(handler));
        }
        Ok(())
    }

    pub async fn load_and_play(&self, req: LoadAndPlayRequest) -> crate::Result<PlayerStatus> {
        let st = PlayerStatus {
            is_playing: false,
            playback_state: "DESKTOP_STUB".into(),
            position_ms: req.start_position_ms.unwrap_or(0).max(0),
            duration_ms: req.duration_ms.unwrap_or(0).max(0),
            video_id: req.video_id,
            title: req.title,
            error: Some("Native audio playback runs on Android (Media3) and iOS (AVPlayer)".into()),
        };
        if let Ok(mut guard) = self.state.lock() {
            *guard = st.clone();
        }
        self.emit_state(&st);
        Ok(st)
    }

    pub async fn pause(&self) -> crate::Result<PlayerStatus> {
        let st = {
            let mut guard = self.state.lock().unwrap();
            guard.is_playing = false;
            guard.clone()
        };
        self.emit_state(&st);
        Ok(st)
    }

    pub async fn resume(&self) -> crate::Result<PlayerStatus> {
        let st = {
            let mut guard = self.state.lock().unwrap();
            guard.is_playing = false;
            guard.clone()
        };
        self.emit_state(&st);
        Ok(st)
    }

    pub async fn seek(&self, req: SeekRequest) -> crate::Result<PlayerStatus> {
        let st = {
            let mut guard = self.state.lock().unwrap();
            guard.position_ms = req.position_ms.max(0);
            guard.clone()
        };
        self.emit_state(&st);
        Ok(st)
    }

    pub async fn stop(&self) -> crate::Result<PlayerStatus> {
        let st = {
            let mut guard = self.state.lock().unwrap();
            guard.is_playing = false;
            guard.position_ms = 0;
            guard.clone()
        };
        self.emit_state(&st);
        Ok(st)
    }

    pub async fn status(&self) -> crate::Result<PlayerStatus> {
        let _ = std::marker::PhantomData::<Error>;
        Ok(self.state.lock().unwrap().clone())
    }

    pub async fn set_navigation(&self, _req: NavigationRequest) -> crate::Result<()> {
        Ok(())
    }
}
