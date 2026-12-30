// Tauri controller for Listen Together: drives `spotibai_core::together::RoomEngine`
// over public Nostr relays and syncs with `PlaybackController`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::json;
use spotibai_core::together::crypto::RoomCode;
use spotibai_core::together::nostr::{RelayPoolHandle, spawn_relay_pool};
use spotibai_core::together::{
    KIND, PlayerAction, RELAYS, RoomEngine, RoomView, StepEffects, now_ms,
};
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

use crate::playback::PlaybackController;

enum RoomCmd {
    Approve(String),
    Reject(String),
    RemoveMember(String),
    SetAskToJoin(bool),
    SetOpen(bool),
    Say(String),
    HostPlayerChanged,
    Leave,
}

#[derive(Clone)]
pub struct TogetherController {
    app: AppHandle,
    playback: PlaybackController,
    cmd_tx: Arc<Mutex<Option<mpsc::UnboundedSender<RoomCmd>>>>,
    last_view: Arc<Mutex<Option<RoomView>>>,
}

impl TogetherController {
    pub fn new(app: AppHandle, playback: PlaybackController) -> Self {
        Self {
            app,
            playback,
            cmd_tx: Arc::new(Mutex::new(None)),
            last_view: Arc::new(Mutex::new(None)),
        }
    }

    pub fn current_view(&self) -> Option<RoomView> {
        self.last_view.lock().unwrap().clone()
    }

    pub fn create_room(&self, name: String, ask_to_join: bool) -> Result<RoomView, String> {
        let raw = RoomCode::generate();
        self.start_room(RoomCode::of(&raw), name, true, ask_to_join)
    }

    pub fn join_room(&self, code_input: String, name: String) -> Result<RoomView, String> {
        let raw = RoomCode::parse(&code_input).ok_or_else(|| {
            "Invalid room code (expected 12 characters like K7QX-M2PA-9DTE)".to_string()
        })?;
        self.start_room(RoomCode::of(&raw), name, false, false)
    }

    pub fn leave_room(&self) {
        if let Some(tx) = self.cmd_tx.lock().unwrap().take() {
            let _ = tx.send(RoomCmd::Leave);
        }
        *self.last_view.lock().unwrap() = None;
        let _ = self.app.emit("together://state", Option::<RoomView>::None);
    }

    pub fn approve(&self, id: String) {
        self.send_cmd(RoomCmd::Approve(id));
    }

    pub fn reject(&self, id: String) {
        self.send_cmd(RoomCmd::Reject(id));
    }

    pub fn remove_member(&self, id: String) {
        self.send_cmd(RoomCmd::RemoveMember(id));
    }

    pub fn set_ask_to_join(&self, on: bool) {
        self.send_cmd(RoomCmd::SetAskToJoin(on));
    }

    pub fn set_open(&self, on: bool) {
        self.send_cmd(RoomCmd::SetOpen(on));
    }

    pub fn say(&self, text: String) {
        self.send_cmd(RoomCmd::Say(text));
    }

    pub fn notify_player_changed(&self) {
        self.send_cmd(RoomCmd::HostPlayerChanged);
    }

    fn send_cmd(&self, cmd: RoomCmd) {
        if let Some(tx) = self.cmd_tx.lock().unwrap().as_ref() {
            let _ = tx.send(cmd);
        }
    }

    fn start_room(
        &self,
        code: RoomCode,
        name: String,
        hosting: bool,
        ask_to_join: bool,
    ) -> Result<RoomView, String> {
        self.leave_room();

        let mut engine = RoomEngine::new(code.clone(), name, hosting, ask_to_join);
        let initial_view = engine.view.clone();
        *self.last_view.lock().unwrap() = Some(initial_view.clone());
        let _ = self.app.emit("together://state", Some(&initial_view));

        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            .saturating_sub(10);
        let filter = json!({
            "kinds": [KIND],
            "#t": [code.tag],
            "since": since,
        });

        let (ev_tx, mut ev_rx) = mpsc::unbounded_channel();
        let (conn_tx, mut conn_rx) = mpsc::unbounded_channel();
        let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel();

        *self.cmd_tx.lock().unwrap() = Some(cmd_tx);

        let relays: Vec<String> = RELAYS.iter().map(|s| (*s).to_string()).collect();

        let app = self.app.clone();
        let playback = self.playback.clone();
        let last_view = Arc::clone(&self.last_view);

        tauri::async_runtime::spawn(async move {
            // Spawn relay tasks inside Tauri's Tokio runtime; sync commands run off-runtime.
            let pool = spawn_relay_pool(relays, filter, ev_tx, conn_tx);
            let mut ticker = tokio::time::interval(Duration::from_millis(400));
            loop {
                let fx: Option<StepEffects> = tokio::select! {
                    Some(count) = conn_rx.recv() => Some(engine.on_relays_changed(count)),
                    Some(ev) = ev_rx.recv() => {
                        let snap = playback.local_together_snapshot();
                        Some(engine.on_event(&ev, &snap, now_ms()))
                    }
                    Some(cmd) = cmd_rx.recv() => {
                        let snap = playback.local_together_snapshot();
                        let now = now_ms();
                        let fx = match cmd {
                            RoomCmd::Approve(id) => engine.approve(&id, &snap, now),
                            RoomCmd::Reject(id) => engine.reject(&id),
                            RoomCmd::RemoveMember(id) => engine.remove_member(&id, &snap, now),
                            RoomCmd::SetAskToJoin(on) => engine.set_ask_to_join(on, &snap, now),
                            RoomCmd::SetOpen(on) => engine.set_open(on, &snap, now),
                            RoomCmd::Say(text) => engine.say(&text, now),
                            RoomCmd::HostPlayerChanged => engine.on_host_player_changed(&snap, now),
                            RoomCmd::Leave => engine.leave(),
                        };
                        Some(fx)
                    }
                    _ = ticker.tick() => {
                        let snap = playback.local_together_snapshot();
                        Some(engine.on_tick(&snap, now_ms()))
                    }
                    else => None,
                };

                let Some(fx) = fx else {
                    pool.close();
                    break;
                };

                apply_effects(&app, &playback, &pool, &last_view, &engine.view, fx).await;
                if engine.view.phase == spotibai_core::together::Phase::Ended {
                    // Brief grace window so goodbye/end event flushes out to relays.
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    pool.close();
                    break;
                }
            }
        });

        Ok(initial_view)
    }
}

async fn apply_effects(
    app: &AppHandle,
    playback: &PlaybackController,
    pool: &RelayPoolHandle,
    last_view: &Arc<Mutex<Option<RoomView>>>,
    view: &RoomView,
    fx: StepEffects,
) {
    for ev in &fx.outbound {
        pool.publish(ev);
    }
    if fx.view_changed {
        *last_view.lock().unwrap() = Some(view.clone());
        let _ = app.emit("together://state", Some(view));
    }
    for notice in fx.notices {
        let _ = app.emit("together://notice", notice);
    }
    for action in fx.actions {
        apply_player_action(playback, action).await;
    }
}

async fn apply_player_action(playback: &PlaybackController, action: PlayerAction) {
    match action {
        PlayerAction::Load {
            tracks,
            start_ms,
            play,
        } => {
            let converted = tracks.into_iter().map(|t| t.to_track()).collect();
            let _ = playback
                .play_context_at(converted, 0, "Listen Together".into(), start_ms, play)
                .await;
        }
        PlayerAction::Play => {
            let _ = playback.resume().await;
        }
        PlayerAction::Pause => {
            let _ = playback.pause().await;
        }
        PlayerAction::Seek(ms) => {
            let _ = playback.seek(ms).await;
        }
        PlayerAction::Next => {
            let _ = playback.skip_next().await;
        }
        PlayerAction::Previous => {
            let _ = playback.skip_previous().await;
        }
        PlayerAction::AddToQueue(track) => {
            let _ = playback.enqueue(track.to_track(), false).await;
        }
        PlayerAction::PlayNow(track) => {
            let _ = playback
                .play_track(track.to_track(), "Listen Together".into(), None)
                .await;
        }
    }
}
