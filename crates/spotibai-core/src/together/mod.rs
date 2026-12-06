// Ported from OpenTune (GPL-3.0): web/app/src/together/session.ts.
// Wire-compatible Listen Together room state machine over public Nostr relays.

pub mod crypto;
pub mod nostr;

use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::catalog::types::{AlbumRef, ArtistRef, Track};

use self::crypto::{RoomCode, RoomKey, SessionKeys};
use self::nostr::{NostrEvent, signed_event};

pub const KIND: u64 = 21420;
pub const RELAYS: [&str; 8] = [
    "wss://relay.primal.net",
    "wss://relay.snort.social",
    "wss://relay.damus.io",
    "wss://nos.lol",
    "wss://nostr.mom",
    "wss://relay.nostr.net",
    "wss://nostr-pub.wellorder.net",
    "wss://offchain.pub",
];

pub const HEARTBEAT_MS: i64 = 2_000;
pub const REQUEST_TIMEOUT_MS: i64 = 30_000;
pub const HERE_MS: i64 = 10_000;
pub const MEMBER_TIMEOUT_MS: i64 = 45_000;
pub const HOST_TIMEOUT_MS: i64 = 25_000;
pub const MAX_CHAT: usize = 100;
pub const DRIFT_MS: i64 = 500;
pub const SETTLE_MS: i64 = 500;

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub fn is_youtube_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
}

impl RoomTrack {
    pub fn from_track(track: &Track) -> Option<Self> {
        if !is_youtube_id(&track.video_id) || track.source.is_some() {
            return None;
        }
        let artist = track
            .artists
            .iter()
            .map(|a| a.name.as_str())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let length = track
            .duration_sec
            .map(|s| format!("{}:{:02}", s / 60, s % 60));
        Some(Self {
            id: track.video_id.clone(),
            title: track.title.clone(),
            artist,
            thumb: track.thumbnail.clone(),
            length,
            album: track.album.as_ref().map(|a| a.name.clone()),
        })
    }

    pub fn to_track(&self) -> Track {
        let duration_sec = self.length.as_deref().and_then(|l| {
            let mut total = 0u32;
            for part in l.split(':') {
                total = total.checked_mul(60)?.checked_add(part.parse().ok()?)?;
            }
            Some(total)
        });
        Track {
            video_id: self.id.clone(),
            title: self.title.clone(),
            artists: if self.artist.is_empty() {
                Vec::new()
            } else {
                vec![ArtistRef {
                    name: self.artist.clone(),
                    id: None,
                }]
            },
            album: self.album.as_ref().map(|name| AlbumRef {
                name: name.clone(),
                id: None,
            }),
            duration_sec,
            explicit: false,
            thumbnail: self.thumb.clone(),
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Connecting,
    Finding,
    Waiting,
    Live,
    Lost,
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatLine {
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub mine: bool,
    #[serde(default)]
    pub system: bool,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomView {
    pub code: String,
    pub hosting: bool,
    pub my_name: String,
    pub my_id: String,
    pub phase: Phase,
    pub relays: usize,
    pub members: Vec<Member>,
    pub host_name: Option<String>,
    pub open: bool,
    pub chat: Vec<ChatLine>,
    pub track: Option<RoomTrack>,
    pub host_private: bool,
    pub holding: bool,
    pub ended_reason: Option<String>,
    pub requests: Vec<Member>,
    pub ask_to_join: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum WireMsg {
    Hello {
        name: String,
    },
    Here {
        name: String,
    },
    Bye,
    State {
        seq: u64,
        host: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track: Option<RoomTrack>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        private: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        playing: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pos: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        next: Option<Vec<RoomTrack>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        members: Option<Vec<Member>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        open: Option<bool>,
    },
    End,
    Ping {
        c: i64,
    },
    Pong {
        c: i64,
        h: i64,
        to: String,
    },
    Ask {
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pos: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track: Option<RoomTrack>,
    },
    Chat {
        text: String,
    },
    Pending {
        to: String,
        host: String,
    },
    Admit {
        to: String,
        key: String,
        epoch: u64,
        host: String,
    },
    Deny {
        to: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        removed: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host: Option<String>,
    },
    Voice {
        id: String,
        seq: u64,
        #[serde(default)]
        last: Option<bool>,
        #[serde(default)]
        live: Option<bool>,
    },
}

impl WireMsg {
    pub fn in_lobby(&self) -> bool {
        matches!(
            self,
            WireMsg::Hello { .. }
                | WireMsg::Bye
                | WireMsg::Pending { .. }
                | WireMsg::Admit { .. }
                | WireMsg::Deny { .. }
                | WireMsg::End
        )
    }
}

#[derive(Debug, Clone)]
pub struct LocalPlayerSnapshot {
    pub current_id: Option<String>,
    pub current_track: Option<RoomTrack>,
    pub upcoming: Vec<RoomTrack>,
    pub playing: bool,
    pub buffering: bool,
    pub position_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerAction {
    Load {
        tracks: Vec<RoomTrack>,
        start_ms: i64,
        play: bool,
    },
    Play,
    Pause,
    Seek(i64),
    Next,
    Previous,
    AddToQueue(RoomTrack),
    PlayNow(RoomTrack),
}

#[derive(Debug, Default)]
pub struct StepEffects {
    pub outbound: Vec<NostrEvent>,
    pub actions: Vec<PlayerAction>,
    pub notices: Vec<String>,
    pub view_changed: bool,
    pub ended: bool,
}

pub fn target_position(playing: bool, pos: i64, at: i64, local_now: i64, offset_ms: i64) -> i64 {
    if !playing {
        pos.max(0)
    } else {
        (pos + (local_now + offset_ms - at)).max(0)
    }
}

pub fn clock_offset(sent_at: i64, host_at: i64, received_at: i64) -> i64 {
    host_at - (sent_at + (received_at - sent_at) / 2)
}

#[derive(Clone)]
struct SeenMember {
    name: String,
    last_seen: i64,
}

#[derive(Clone)]
struct LastState {
    seq: u64,
    track: Option<RoomTrack>,
    private: bool,
    playing: bool,
    pos: i64,
    at: i64,
    next: Vec<RoomTrack>,
    members: Vec<Member>,
}

/// Pure, deterministic Listen Together room engine driven by events and ticks.
pub struct RoomEngine {
    pub code: RoomCode,
    keys: SessionKeys,
    room_key: Option<RoomKey>,
    epoch: u64,
    requests: HashMap<String, SeenMember>,
    members: HashMap<String, SeenMember>,
    dropped: HashMap<String, String>,
    pub view: RoomView,

    // host
    seq: u64,
    open: bool,
    ask_to_join: bool,
    last_sent: Option<LastState>,
    last_sent_local: i64,

    // guest
    host_key: Option<String>,
    last: Option<LastState>,
    last_at: i64,
    offset: i64,
    best_rtt: i64,
    settle_until: i64,
    holding: bool,
    last_here: i64,
    last_knock: i64,
    ping_burst: u32,
    last_ping: i64,
}

impl RoomEngine {
    pub fn new(code: RoomCode, my_name: String, hosting: bool, ask_to_join: bool) -> Self {
        let keys = SessionKeys::generate();
        let my_id = keys.public_hex.clone();
        let room_key = hosting.then(|| RoomKey::random(&code.tag));
        let clean_name = if my_name.trim().is_empty() {
            "Listener".to_string()
        } else {
            my_name.trim().chars().take(30).collect()
        };
        let mut engine = Self {
            view: RoomView {
                code: code.raw.clone(),
                hosting,
                my_name: clean_name.clone(),
                my_id: my_id.clone(),
                phase: Phase::Connecting,
                relays: 0,
                members: if hosting {
                    vec![Member {
                        id: my_id,
                        name: clean_name.clone(),
                        host: Some(true),
                    }]
                } else {
                    Vec::new()
                },
                host_name: hosting.then_some(clean_name),
                open: false,
                chat: Vec::new(),
                track: None,
                host_private: false,
                holding: false,
                ended_reason: None,
                requests: Vec::new(),
                ask_to_join,
            },
            code,
            keys,
            room_key,
            epoch: 0,
            requests: HashMap::new(),
            members: HashMap::new(),
            dropped: HashMap::new(),
            seq: 0,
            open: false,
            ask_to_join,
            last_sent: None,
            last_sent_local: 0,
            host_key: None,
            last: None,
            last_at: 0,
            offset: 0,
            best_rtt: i64::MAX,
            settle_until: 0,
            holding: false,
            last_here: 0,
            last_knock: 0,
            ping_burst: 0,
            last_ping: 0,
        };
        if hosting {
            engine.push_system("Room open. Share the code so friends can join.", now_ms());
        }
        engine
    }

    pub fn on_relays_changed(&mut self, count: usize) -> StepEffects {
        let mut fx = StepEffects::default();
        self.view.relays = count;
        if self.view.phase == Phase::Connecting && count > 0 {
            self.view.phase = if self.view.hosting {
                Phase::Live
            } else {
                Phase::Finding
            };
        }
        fx.view_changed = true;
        fx
    }

    pub fn leave(&mut self) -> StepEffects {
        let mut fx = StepEffects::default();
        let msg = if self.view.hosting {
            WireMsg::End
        } else {
            WireMsg::Bye
        };
        self.emit_msg(&msg, &mut fx);
        self.view.phase = Phase::Ended;
        fx.view_changed = true;
        fx.ended = true;
        fx
    }

    pub fn say(&mut self, text: &str, now: i64) -> StepEffects {
        let mut fx = StepEffects::default();
        let trimmed: String = text.trim().chars().take(300).collect();
        if trimmed.is_empty() {
            return fx;
        }
        if self.room_key.is_none() {
            fx.notices
                .push("You can chat once you're let in".to_string());
            return fx;
        }
        self.emit_msg(
            &WireMsg::Chat {
                text: trimmed.clone(),
            },
            &mut fx,
        );
        self.push_chat(
            ChatLine {
                name: self.view.my_name.clone(),
                text: trimmed,
                mine: true,
                system: false,
                at: now,
            },
            &mut fx,
        );
        fx
    }

    pub fn approve(&mut self, id: &str, player: &LocalPlayerSnapshot, now: i64) -> StepEffects {
        let mut fx = StepEffects::default();
        if !self.view.hosting {
            return fx;
        }
        if let Some(req) = self.requests.remove(id) {
            self.let_in(id, req.name, player, now, &mut fx);
        }
        fx
    }

    pub fn reject(&mut self, id: &str) -> StepEffects {
        let mut fx = StepEffects::default();
        if !self.view.hosting || self.requests.remove(id).is_none() {
            return fx;
        }
        self.emit_msg(
            &WireMsg::Deny {
                to: id.to_string(),
                removed: None,
                host: Some(self.view.my_name.clone()),
            },
            &mut fx,
        );
        self.view.requests = self.request_list();
        fx.view_changed = true;
        fx
    }

    pub fn remove_member(
        &mut self,
        id: &str,
        player: &LocalPlayerSnapshot,
        now: i64,
    ) -> StepEffects {
        let mut fx = StepEffects::default();
        if !self.view.hosting {
            return fx;
        }
        let Some(m) = self.members.remove(id) else {
            return fx;
        };
        self.room_key = Some(RoomKey::random(&self.code.tag));
        self.epoch += 1;
        self.emit_msg(
            &WireMsg::Deny {
                to: id.to_string(),
                removed: Some(true),
                host: Some(self.view.my_name.clone()),
            },
            &mut fx,
        );
        let others: Vec<String> = self.members.keys().cloned().collect();
        for other in others {
            self.emit_admit(&other, &mut fx);
        }
        self.push_system(&format!("{} was removed", m.name), now);
        self.view.members = self.member_list();
        self.send_state(player, now, &mut fx);
        fx.view_changed = true;
        fx
    }

    pub fn set_ask_to_join(
        &mut self,
        on: bool,
        player: &LocalPlayerSnapshot,
        now: i64,
    ) -> StepEffects {
        let mut fx = StepEffects::default();
        if !self.view.hosting {
            return fx;
        }
        self.ask_to_join = on;
        self.view.ask_to_join = on;
        fx.view_changed = true;
        if !on {
            let pending: Vec<(String, String)> = self
                .requests
                .drain()
                .map(|(id, m)| (id, m.name))
                .collect();
            for (id, name) in pending {
                self.let_in(&id, name, player, now, &mut fx);
            }
        }
        fx
    }

    pub fn set_open(&mut self, on: bool, player: &LocalPlayerSnapshot, now: i64) -> StepEffects {
        let mut fx = StepEffects::default();
        if !self.view.hosting {
            return fx;
        }
        self.open = on;
        self.view.open = on;
        self.send_state(player, now, &mut fx);
        fx.view_changed = true;
        fx
    }

    pub fn on_host_player_changed(
        &mut self,
        player: &LocalPlayerSnapshot,
        now: i64,
    ) -> StepEffects {
        let mut fx = StepEffects::default();
        if self.view.hosting && self.view.phase != Phase::Ended {
            self.send_state(player, now, &mut fx);
        }
        fx
    }

    pub fn guest_ask(
        &mut self,
        action: &str,
        pos: Option<i64>,
        track: Option<RoomTrack>,
    ) -> StepEffects {
        let mut fx = StepEffects::default();
        if self.view.hosting || self.view.phase != Phase::Live {
            return fx;
        }
        if !self.view.open && action != "add" {
            fx.notices.push(format!(
                "Only {} can control playback",
                self.view.host_name.as_deref().unwrap_or("the host")
            ));
            return fx;
        }
        self.emit_msg(
            &WireMsg::Ask {
                action: action.to_string(),
                pos,
                track,
            },
            &mut fx,
        );
        fx
    }

    pub fn on_tick(&mut self, player: &LocalPlayerSnapshot, now: i64) -> StepEffects {
        let mut fx = StepEffects::default();
        if self.view.phase == Phase::Ended {
            return fx;
        }
        if self.view.hosting {
            let jumped = self.last_sent.as_ref().is_some_and(|s| {
                s.track.is_some()
                    && (player.position_ms - target_position(s.playing, s.pos, s.at, now, 0)).abs()
                        > 2_000
            });
            if jumped || now - self.last_sent_local > HEARTBEAT_MS {
                self.send_state(player, now, &mut fx);
            }
            let before_req = self.requests.len();
            self.requests
                .retain(|_, r| now - r.last_seen <= REQUEST_TIMEOUT_MS);
            if self.requests.len() != before_req {
                self.view.requests = self.request_list();
                fx.view_changed = true;
            }
            let gone: Vec<(String, String)> = self
                .members
                .iter()
                .filter(|(_, m)| now - m.last_seen > MEMBER_TIMEOUT_MS)
                .map(|(id, m)| (id.clone(), m.name.clone()))
                .collect();
            if !gone.is_empty() {
                for (id, name) in gone {
                    self.members.remove(&id);
                    self.dropped.insert(id, name.clone());
                    self.push_system(&format!("{name} left"), now);
                }
                self.view.members = self.member_list();
                fx.view_changed = true;
            }
        } else {
            // Guest knocking / presence
            if self.view.relays > 0 {
                let listed = self.room_key.is_some()
                    && self
                        .last
                        .as_ref()
                        .is_some_and(|s| s.members.iter().any(|m| m.id == self.view.my_id));
                if (!listed || self.view.phase == Phase::Lost) && now - self.last_knock >= 2_000 {
                    self.last_knock = now;
                    self.emit_msg(
                        &WireMsg::Hello {
                            name: self.view.my_name.clone(),
                        },
                        &mut fx,
                    );
                } else if listed && now - self.last_here >= HERE_MS {
                    self.last_here = now;
                    self.emit_msg(
                        &WireMsg::Here {
                            name: self.view.my_name.clone(),
                        },
                        &mut fx,
                    );
                }
            }
            // Clock sync ping
            if self.host_key.is_some()
                && ((self.ping_burst < 6 && now - self.last_ping >= 400)
                    || now - self.last_ping >= 15_000)
            {
                self.ping_burst = self.ping_burst.saturating_add(1);
                self.last_ping = now;
                self.emit_msg(&WireMsg::Ping { c: now }, &mut fx);
            }
            // Host timeout + drift check
            if self.view.phase == Phase::Live && now - self.last_at > HOST_TIMEOUT_MS {
                self.view.phase = Phase::Lost;
                fx.notices.push("Lost touch with the host".to_string());
                fx.view_changed = true;
            }
            if self.view.phase == Phase::Live {
                if let Some(last) = self.last.clone() {
                    self.follow(&last, false, player, now, &mut fx);
                }
            }
        }
        fx
    }

    pub fn on_event(
        &mut self,
        event: &NostrEvent,
        player: &LocalPlayerSnapshot,
        now: i64,
    ) -> StepEffects {
        let mut fx = StepEffects::default();
        if self.view.phase == Phase::Ended || event.pubkey == self.view.my_id {
            return fx;
        }
        let mut in_room = false;
        let plain = if let Some(ref rk) = self.room_key {
            if let Some(p) = rk.open(&event.content) {
                in_room = true;
                Some(p)
            } else {
                self.code.open(&event.content)
            }
        } else {
            self.code.open(&event.content)
        };
        let Some(plain) = plain else {
            return fx;
        };
        let Ok(msg) = serde_json::from_str::<WireMsg>(&plain) else {
            return fx;
        };
        if !in_room && !msg.in_lobby() {
            return fx;
        }
        if self.view.hosting {
            self.host_handle(&event.pubkey, msg, player, now, &mut fx);
        } else {
            self.guest_handle(&event.pubkey, msg, player, now, &mut fx);
        }
        fx
    }

    fn host_handle(
        &mut self,
        from: &str,
        msg: WireMsg,
        player: &LocalPlayerSnapshot,
        now: i64,
        fx: &mut StepEffects,
    ) {
        if !msg.in_lobby() && !self.members.contains_key(from) {
            if let Some(name) = self.dropped.remove(from) {
                self.rejoin(from, name, player, now, fx);
            } else {
                return;
            }
        }
        if let Some(m) = self.members.get_mut(from) {
            m.last_seen = now;
        }
        match msg {
            WireMsg::Hello { name } => {
                let clean: String = name.trim().chars().take(30).collect();
                let clean = if clean.is_empty() {
                    "Someone".to_string()
                } else {
                    clean
                };
                if self.members.contains_key(from) {
                    self.emit_admit(from, fx);
                    self.send_state(player, now, fx);
                } else if self.dropped.contains_key(from) {
                    self.rejoin(from, clean, player, now, fx);
                } else if !self.ask_to_join {
                    self.let_in(from, clean, player, now, fx);
                } else {
                    if let Some(existing) = self.requests.get_mut(from) {
                        existing.last_seen = now;
                    } else {
                        self.requests.insert(
                            from.to_string(),
                            SeenMember {
                                name: clean.clone(),
                                last_seen: now,
                            },
                        );
                        self.view.requests = self.request_list();
                        fx.notices.push(format!("{clean} wants to join"));
                        fx.view_changed = true;
                    }
                    self.emit_msg(
                        &WireMsg::Pending {
                            to: from.to_string(),
                            host: self.view.my_name.clone(),
                        },
                        fx,
                    );
                }
            }
            WireMsg::Bye => {
                if self.requests.remove(from).is_some() {
                    self.view.requests = self.request_list();
                    fx.view_changed = true;
                } else if let Some(m) = self.members.remove(from) {
                    self.push_system(&format!("{} left", m.name), now);
                    self.view.members = self.member_list();
                    self.send_state(player, now, fx);
                    fx.view_changed = true;
                }
            }
            WireMsg::Ping { c } => {
                self.emit_msg(
                    &WireMsg::Pong {
                        c,
                        h: now,
                        to: from.to_string(),
                    },
                    fx,
                );
            }
            WireMsg::Ask { action, pos, track } => {
                let who = self
                    .members
                    .get(from)
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| "Someone".into());
                if action == "add" || (action == "now" && !self.open) {
                    if let Some(t) = track {
                        self.push_system(&format!("{who} added {}", t.title), now);
                        fx.actions.push(PlayerAction::AddToQueue(t));
                        fx.view_changed = true;
                    }
                    return;
                }
                if action == "now" {
                    if let Some(t) = track {
                        self.push_system(&format!("{who} played {}", t.title), now);
                        fx.actions.push(PlayerAction::PlayNow(t));
                        fx.view_changed = true;
                    }
                    return;
                }
                if !self.open {
                    return;
                }
                match action.as_str() {
                    "play" => {
                        fx.actions.push(PlayerAction::Play);
                        self.push_system(&format!("{who} resumed the music"), now);
                        fx.view_changed = true;
                    }
                    "pause" => {
                        fx.actions.push(PlayerAction::Pause);
                        self.push_system(&format!("{who} paused the music"), now);
                        fx.view_changed = true;
                    }
                    "seek" => fx.actions.push(PlayerAction::Seek(pos.unwrap_or(0))),
                    "next" => {
                        fx.actions.push(PlayerAction::Next);
                        self.push_system(&format!("{who} skipped to the next song"), now);
                        fx.view_changed = true;
                    }
                    "prev" => {
                        fx.actions.push(PlayerAction::Previous);
                        self.push_system(&format!("{who} went back a song"), now);
                        fx.view_changed = true;
                    }
                    _ => {}
                }
            }
            WireMsg::Chat { text } => {
                let name = self
                    .members
                    .get(from)
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| "Someone".into());
                self.push_chat(
                    ChatLine {
                        name,
                        text: text.chars().take(300).collect(),
                        mine: false,
                        system: false,
                        at: now,
                    },
                    fx,
                );
            }
            WireMsg::Voice { last, live, .. } => {
                if last.unwrap_or(false) && !live.unwrap_or(false) {
                    let name = self
                        .members
                        .get(from)
                        .map(|m| m.name.clone())
                        .unwrap_or_else(|| "Someone".into());
                    self.push_chat(
                        ChatLine {
                            name,
                            text: "sent a voice note".into(),
                            mine: false,
                            system: false,
                            at: now,
                        },
                        fx,
                    );
                }
            }
            _ => {}
        }
    }

    fn guest_handle(
        &mut self,
        from: &str,
        msg: WireMsg,
        player: &LocalPlayerSnapshot,
        now: i64,
        fx: &mut StepEffects,
    ) {
        match msg {
            WireMsg::Pending { to, host } => {
                if to == self.view.my_id
                    && self.room_key.is_none()
                    && self.host_key.as_deref().is_none_or(|h| h == from)
                {
                    self.host_key = Some(from.to_string());
                    self.view.phase = Phase::Waiting;
                    self.view.host_name = Some(host);
                    fx.view_changed = true;
                }
            }
            WireMsg::Admit {
                to,
                key,
                epoch,
                host,
            } => {
                if to == self.view.my_id
                    && self.host_key.as_deref().is_none_or(|h| h == from)
                    && epoch >= self.epoch
                {
                    if let Some(rk) =
                        RoomKey::unwrap(&key, &self.keys.private, from, &self.code.tag)
                    {
                        self.host_key = Some(from.to_string());
                        self.room_key = Some(rk);
                        self.epoch = epoch;
                        self.view.host_name = Some(host);
                        if matches!(self.view.phase, Phase::Waiting | Phase::Connecting) {
                            self.view.phase = Phase::Finding;
                        }
                        fx.view_changed = true;
                    }
                }
            }
            WireMsg::Deny { to, removed, host } => {
                if to == self.view.my_id
                    && self.host_key.as_deref().is_none_or(|h| h == from)
                {
                    let h = host
                        .or_else(|| self.view.host_name.clone())
                        .unwrap_or_else(|| "The host".into());
                    self.view.phase = Phase::Ended;
                    self.view.ended_reason = Some(if removed.unwrap_or(false) {
                        format!("{h} removed you from the room")
                    } else {
                        format!("{h} didn't let you in")
                    });
                    fx.view_changed = true;
                    fx.ended = true;
                }
            }
            WireMsg::State {
                seq,
                host,
                track,
                private,
                playing,
                pos,
                at,
                next,
                members,
                open,
            } => {
                if self.host_key.is_none() {
                    self.host_key = Some(from.to_string());
                }
                if self.host_key.as_deref() != Some(from) {
                    return;
                }
                if self.last.as_ref().is_some_and(|l| l.seq >= seq) {
                    return;
                }
                let first = self.last.is_none();
                let before: HashSet<String> = self
                    .last
                    .as_ref()
                    .map(|l| l.members.iter().map(|m| m.id.clone()).collect())
                    .unwrap_or_default();
                let previous = self.view.members.clone();
                let mems = members.unwrap_or_default();
                let mut with_me = mems.clone();
                if !with_me.iter().any(|m| m.id == self.view.my_id) {
                    with_me.push(Member {
                        id: self.view.my_id.clone(),
                        name: self.view.my_name.clone(),
                        host: None,
                    });
                }
                let state = LastState {
                    seq,
                    track: track.clone(),
                    private: private.unwrap_or(false),
                    playing: playing.unwrap_or(false),
                    pos: pos.unwrap_or(0),
                    at: at.unwrap_or(now),
                    next: next.unwrap_or_default(),
                    members: mems.clone(),
                };
                self.last = Some(state.clone());
                self.last_at = now;
                self.view.phase = Phase::Live;
                self.view.host_name = Some(host.clone());
                self.view.members = with_me;
                self.view.open = open.unwrap_or(false);
                self.view.track = track;
                self.view.host_private = state.private;
                if first {
                    self.push_system(&format!("You joined {host}'s room"), now);
                } else {
                    for m in &mems {
                        if !before.contains(&m.id) && m.id != self.view.my_id {
                            self.push_system(&format!("{} joined", m.name), now);
                        }
                    }
                    let cur_ids: HashSet<&str> = mems.iter().map(|m| m.id.as_str()).collect();
                    for m in &previous {
                        if before.contains(&m.id)
                            && !cur_ids.contains(m.id.as_str())
                            && m.id != self.view.my_id
                        {
                            self.push_system(&format!("{} left", m.name), now);
                        }
                    }
                }
                self.follow(&state, true, player, now, fx);
                fx.view_changed = true;
            }
            WireMsg::End => {
                if self.host_key.as_deref() == Some(from) {
                    let h = self
                        .view
                        .host_name
                        .clone()
                        .unwrap_or_else(|| "The host".into());
                    self.view.phase = Phase::Ended;
                    self.view.ended_reason = Some(format!("{h} ended the room"));
                    fx.view_changed = true;
                    fx.ended = true;
                }
            }
            WireMsg::Pong { c, h, to } => {
                if self.host_key.as_deref() == Some(from) && to == self.view.my_id {
                    let rtt = now - c;
                    if (0..=10_000).contains(&rtt) && rtt <= self.best_rtt.saturating_add(50) {
                        self.best_rtt = self.best_rtt.min(rtt);
                        self.offset = clock_offset(c, h, now);
                    }
                }
            }
            WireMsg::Chat { text } => {
                let name = self
                    .view
                    .members
                    .iter()
                    .find(|m| m.id == from)
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| "Someone".into());
                self.push_chat(
                    ChatLine {
                        name,
                        text: text.chars().take(300).collect(),
                        mine: false,
                        system: false,
                        at: now,
                    },
                    fx,
                );
            }
            _ => {}
        }
    }

    fn follow(
        &mut self,
        s: &LastState,
        fresh: bool,
        player: &LocalPlayerSnapshot,
        now: i64,
        fx: &mut StepEffects,
    ) {
        let Some(ref track) = s.track else {
            if s.private && player.playing && !self.holding {
                fx.actions.push(PlayerAction::Pause);
            }
            return;
        };
        let target = target_position(s.playing, s.pos, s.at, now, self.offset);
        if player.current_id.as_deref() != Some(track.id.as_str()) {
            if !fresh && now < self.settle_until {
                return;
            }
            let mut tracks = Vec::with_capacity(1 + s.next.len());
            tracks.push(track.clone());
            tracks.extend(s.next.iter().cloned());
            fx.actions.push(PlayerAction::Load {
                tracks,
                start_ms: target,
                play: s.playing && !self.holding,
            });
            self.settle_until = now + SETTLE_MS * 4;
            return;
        }
        if self.holding {
            return;
        }
        if s.playing {
            if !player.playing {
                fx.actions.push(PlayerAction::Play);
            }
            if player.buffering || now < self.settle_until {
                return;
            }
            if (player.position_ms - target).abs() > DRIFT_MS {
                fx.actions.push(PlayerAction::Seek(target));
                self.settle_until = now + SETTLE_MS;
            }
        } else {
            if player.playing {
                fx.actions.push(PlayerAction::Pause);
            }
            if (player.position_ms - s.pos).abs() > 150 {
                fx.actions.push(PlayerAction::Seek(s.pos));
            }
        }
    }

    fn let_in(
        &mut self,
        id: &str,
        name: String,
        player: &LocalPlayerSnapshot,
        now: i64,
        fx: &mut StepEffects,
    ) {
        self.requests.remove(id);
        self.members.insert(
            id.to_string(),
            SeenMember {
                name: name.clone(),
                last_seen: now,
            },
        );
        self.emit_admit(id, fx);
        self.push_system(&format!("{name} joined"), now);
        self.view.members = self.member_list();
        self.view.requests = self.request_list();
        self.send_state(player, now, fx);
        fx.view_changed = true;
    }

    fn rejoin(
        &mut self,
        id: &str,
        name: String,
        player: &LocalPlayerSnapshot,
        now: i64,
        fx: &mut StepEffects,
    ) {
        self.dropped.remove(id);
        self.requests.remove(id);
        self.members.insert(
            id.to_string(),
            SeenMember {
                name: name.clone(),
                last_seen: now,
            },
        );
        self.emit_admit(id, fx);
        self.push_system(&format!("{name} is back"), now);
        self.view.members = self.member_list();
        self.view.requests = self.request_list();
        self.send_state(player, now, fx);
        fx.view_changed = true;
    }

    fn emit_admit(&self, id: &str, fx: &mut StepEffects) {
        let Some(ref rk) = self.room_key else {
            return;
        };
        if let Some(wrapped) = rk.wrap_for(&self.keys.private, id) {
            self.emit_msg(
                &WireMsg::Admit {
                    to: id.to_string(),
                    key: wrapped,
                    epoch: self.epoch,
                    host: self.view.my_name.clone(),
                },
                fx,
            );
        }
    }

    fn send_state(&mut self, player: &LocalPlayerSnapshot, now: i64, fx: &mut StepEffects) {
        self.seq += 1;
        let private = player.current_id.is_some() && player.current_track.is_none();
        let members = self.member_list();
        let next: Vec<RoomTrack> = player.upcoming.iter().take(10).cloned().collect();
        let playing = player.playing && !player.buffering;
        let pos = player.position_ms.max(0);
        let msg = WireMsg::State {
            seq: self.seq,
            host: self.view.my_name.clone(),
            track: player.current_track.clone(),
            private: Some(private),
            playing: Some(playing),
            pos: Some(pos),
            at: Some(now),
            next: Some(next.clone()),
            members: Some(members.clone()),
            open: Some(self.open),
        };
        self.last_sent = Some(LastState {
            seq: self.seq,
            track: player.current_track.clone(),
            private,
            playing,
            pos,
            at: now,
            next,
            members: members.clone(),
        });
        self.last_sent_local = now;
        self.view.track = player.current_track.clone();
        self.view.host_private = private;
        self.view.open = self.open;
        self.view.members = members;
        self.emit_msg(&msg, fx);
        fx.view_changed = true;
    }

    fn emit_msg(&self, msg: &WireMsg, fx: &mut StepEffects) {
        let Ok(plain) = serde_json::to_string(msg) else {
            return;
        };
        let sealed = if msg.in_lobby() {
            self.code.seal(&plain).ok()
        } else {
            self.room_key.as_ref().and_then(|rk| rk.seal(&plain).ok())
        };
        let Some(content) = sealed else {
            return;
        };
        if let Ok(ev) = signed_event(
            &self.keys,
            KIND,
            vec![vec!["t".into(), self.code.tag.clone()]],
            content,
        ) {
            fx.outbound.push(ev);
        }
    }

    fn member_list(&self) -> Vec<Member> {
        let mut out = vec![Member {
            id: self.view.my_id.clone(),
            name: self.view.my_name.clone(),
            host: Some(true),
        }];
        for (id, m) in &self.members {
            out.push(Member {
                id: id.clone(),
                name: m.name.clone(),
                host: None,
            });
        }
        out
    }

    fn request_list(&self) -> Vec<Member> {
        self.requests
            .iter()
            .map(|(id, m)| Member {
                id: id.clone(),
                name: m.name.clone(),
                host: None,
            })
            .collect()
    }

    fn push_system(&mut self, text: &str, now: i64) {
        self.view.chat.push(ChatLine {
            name: String::new(),
            text: text.to_string(),
            mine: false,
            system: true,
            at: now,
        });
        if self.view.chat.len() > MAX_CHAT {
            let excess = self.view.chat.len() - MAX_CHAT;
            self.view.chat.drain(0..excess);
        }
    }

    fn push_chat(&mut self, line: ChatLine, fx: &mut StepEffects) {
        self.view.chat.push(line);
        if self.view.chat.len() > MAX_CHAT {
            let excess = self.view.chat.len() - MAX_CHAT;
            self.view.chat.drain(0..excess);
        }
        fx.view_changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_player() -> LocalPlayerSnapshot {
        LocalPlayerSnapshot {
            current_id: None,
            current_track: None,
            upcoming: Vec::new(),
            playing: false,
            buffering: false,
            position_ms: 0,
        }
    }

    #[test]
    fn host_and_guest_complete_approval_sync_and_chat() {
        let raw = RoomCode::generate();
        let mut host = RoomEngine::new(RoomCode::of(&raw), "Host".into(), true, true);
        let mut guest = RoomEngine::new(RoomCode::of(&raw), "Guest".into(), false, false);
        host.on_relays_changed(2);
        guest.on_relays_changed(2);

        let host_player = LocalPlayerSnapshot {
            current_id: Some("dQw4w9WgXcQ".into()),
            current_track: Some(RoomTrack {
                id: "dQw4w9WgXcQ".into(),
                title: "Never Gonna Give You Up".into(),
                artist: "Rick Astley".into(),
                thumb: None,
                length: Some("3:33".into()),
                album: None,
            }),
            upcoming: Vec::new(),
            playing: true,
            buffering: false,
            position_ms: 15_000,
        };
        let guest_player = empty_player();

        // Guest knocks
        let fx_knock = guest.on_tick(&guest_player, 5_000);
        assert_eq!(fx_knock.outbound.len(), 1);

        // Host receives knock -> pending
        let fx_pending = host.on_event(&fx_knock.outbound[0], &host_player, 5_100);
        assert_eq!(host.view.requests.len(), 1);
        assert_eq!(fx_pending.outbound.len(), 1);

        // Guest sees pending -> waiting
        guest.on_event(&fx_pending.outbound[0], &guest_player, 5_200);
        assert_eq!(guest.view.phase, Phase::Waiting);

        // Host approves guest
        let guest_id = host.view.requests[0].id.clone();
        let fx_approve = host.approve(&guest_id, &host_player, 5_300);
        assert_eq!(fx_approve.outbound.len(), 2); // admit + state

        // Guest receives admit then state -> live + Load action
        guest.on_event(&fx_approve.outbound[0], &guest_player, 5_400);
        let fx_live = guest.on_event(&fx_approve.outbound[1], &guest_player, 5_500);
        assert_eq!(guest.view.phase, Phase::Live);
        assert!(matches!(
            fx_live.actions.first(),
            Some(PlayerAction::Load { play: true, .. })
        ));

        // Guest chats -> Host receives
        let fx_chat = guest.say("hello!", 5_600);
        assert_eq!(fx_chat.outbound.len(), 1);
        host.on_event(&fx_chat.outbound[0], &host_player, 5_700);
        assert!(host.view.chat.iter().any(|c| c.text == "hello!"));
    }
}
