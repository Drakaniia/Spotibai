use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::catalog::types::Track;
use crate::queue::shuffle::{ShuffleMode, shuffle_order};
use crate::queue::timeline::{BACK_RESTARTS_AFTER_SEC, compute_jump_order, sectioned_order};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueTier {
    Context,
    User,
    Autoplay,
}

impl QueueTier {
    fn as_str(self) -> &'static str {
        match self {
            Self::Context => "context",
            Self::User => "user",
            Self::Autoplay => "autoplay",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueEntry {
    pub entry_id: String,
    pub track: Track,
    pub tier: QueueTier,
    #[serde(default)]
    pub smart: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub entries: Vec<QueueEntry>,
    pub current_index: Option<usize>,
    pub source_title: String,
    pub source_href: Option<String>,
    pub shuffle: bool,
    pub smart_shuffle: bool,
    pub repeat: RepeatMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueStep {
    Play { track: Track, index: usize },
    RestartCurrent,
    Stop,
}

/// Smart Shuffle mixes one radio track in after every this many upcoming songs.
pub const SMART_MIX_EVERY: usize = 3;

/// Rust-owned playback queue (SPEC §7), backed by the gated `queue::timeline` ordering rules.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct QueueState {
    entries: Vec<QueueEntry>,
    current_index: Option<usize>,
    source_title: String,
    source_href: Option<String>,
    shuffle: bool,
    shuffle_mode: ShuffleMode,
    smart_shuffle_enabled: bool,
    smart_shuffle: bool,
    smart_interval: usize,
    keep_queued: bool,
    play_next_in_order: bool,
    unshuffled_order: Vec<String>,
    mixed_ids: HashSet<String>,
    repeat: RepeatMode,
    next_id: u64,
}

impl Default for QueueState {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            current_index: None,
            source_title: String::new(),
            source_href: None,
            shuffle: false,
            shuffle_mode: ShuffleMode::Balanced,
            smart_shuffle_enabled: false,
            smart_shuffle: false,
            smart_interval: SMART_MIX_EVERY,
            keep_queued: true,
            play_next_in_order: true,
            unshuffled_order: Vec::new(),
            mixed_ids: HashSet::new(),
            repeat: RepeatMode::Off,
            next_id: 0,
        }
    }
}

impl QueueState {
    /// Repairs indices/counters if a persisted queue snapshot was partially stale.
    pub fn sanitize_after_restore(&mut self) {
        if self.current_index.is_some_and(|i| i >= self.entries.len()) {
            self.current_index = if self.entries.is_empty() { None } else { Some(0) };
        }
        self.next_id = self.next_id.max(self.entries.len() as u64);
    }
}

impl QueueState {
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc_id(&mut self) -> String {
        self.next_id += 1;
        format!("q-{}", self.next_id)
    }

    pub fn current(&self) -> Option<&QueueEntry> {
        self.current_index.and_then(|i| self.entries.get(i))
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.current().map(|e| &e.track)
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    pub fn source_title(&self) -> &str {
        &self.source_title
    }

    pub fn source_href(&self) -> Option<&str> {
        self.source_href.as_deref()
    }

    pub fn set_source_href(&mut self, href: Option<String>) {
        self.source_href = href.filter(|h| !h.is_empty());
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn smart_shuffle(&self) -> bool {
        self.smart_shuffle
    }

    pub fn smart_shuffle_enabled(&self) -> bool {
        self.smart_shuffle_enabled
    }

    pub fn set_smart_shuffle_enabled(&mut self, enabled: bool) {
        self.smart_shuffle_enabled = enabled;
        if !enabled && self.smart_shuffle {
            self.smart_shuffle = false;
            self.drop_mixed();
        }
    }

    pub fn smart_interval(&self) -> usize {
        self.smart_interval
    }

    pub fn set_smart_interval(&mut self, every: usize) {
        self.smart_interval = every.clamp(1, 10);
    }

    pub fn shuffle_mode(&self) -> ShuffleMode {
        self.shuffle_mode
    }

    pub fn set_shuffle_mode(&mut self, mode: ShuffleMode) {
        self.shuffle_mode = mode;
    }

    pub fn set_keep_queued(&mut self, keep: bool) {
        self.keep_queued = keep;
    }

    pub fn set_play_next_in_order(&mut self, enabled: bool) {
        self.play_next_in_order = enabled;
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn has_next(&self) -> bool {
        match self.current_index {
            Some(i) => {
                i + 1 < self.entries.len()
                    || (self.repeat == RepeatMode::All && !self.entries.is_empty())
            }
            None => false,
        }
    }

    pub fn peek_next(&self) -> Option<&Track> {
        let cur = self.current_index?;
        if cur + 1 < self.entries.len() {
            return self.entries.get(cur + 1).map(|e| &e.track);
        }
        if self.repeat == RepeatMode::All {
            return self.entries.first().map(|e| &e.track);
        }
        None
    }

    pub fn has_previous(&self) -> bool {
        self.current_index.is_some()
    }

    pub fn remaining_after_current(&self) -> usize {
        match self.current_index {
            Some(i) => self.entries.len().saturating_sub(i + 1),
            None => 0,
        }
    }

    pub fn autoplay_seed_and_existing(&self) -> Option<(String, Vec<Track>)> {
        let cur = self.current_index?;
        let seed = self
            .entries
            .last()
            .or_else(|| self.entries.get(cur))?
            .track
            .video_id
            .clone();
        let existing = self.entries.iter().map(|e| e.track.clone()).collect();
        Some((seed, existing))
    }

    pub fn append_autoplay(&mut self, tracks: Vec<Track>) {
        if self.current_index.is_none() {
            return;
        }
        for track in tracks {
            let entry_id = self.alloc_id();
            self.entries.push(QueueEntry {
                entry_id,
                track,
                tier: QueueTier::Autoplay,
                smart: false,
            });
        }
    }

    pub fn clear_autoplay(&mut self) {
        let cur = self.current_index;
        let mut removed_ids = Vec::new();
        let mut idx = 0usize;
        self.entries.retain(|e| {
            let keep = e.tier != QueueTier::Autoplay || cur.is_some_and(|c| idx <= c);
            if !keep {
                removed_ids.push(e.entry_id.clone());
            }
            idx += 1;
            keep
        });
        if !removed_ids.is_empty() {
            self.unshuffled_order.retain(|id| !removed_ids.contains(id));
        }
    }

    pub fn snapshot(&self) -> QueueSnapshot {
        QueueSnapshot {
            entries: self.entries.clone(),
            current_index: self.current_index,
            source_title: self.source_title.clone(),
            source_href: self.source_href.clone(),
            shuffle: self.shuffle,
            smart_shuffle: self.smart_shuffle,
            repeat: self.repeat,
        }
    }

    fn upcoming_user_entries(&self) -> Vec<QueueEntry> {
        let Some(cur) = self.current_index else {
            return Vec::new();
        };
        self.entries
            .get(cur + 1..)
            .unwrap_or(&[])
            .iter()
            .filter(|e| e.tier == QueueTier::User)
            .cloned()
            .collect()
    }

    /// Starts playback of an ordered context (album, playlist, artist top songs, etc.),
    /// preserving any upcoming user-queued tracks right after the selected track.
    pub fn play_context(
        &mut self,
        tracks: Vec<Track>,
        start_index: usize,
        source_title: String,
    ) -> Option<Track> {
        if tracks.is_empty() {
            self.entries.clear();
            self.current_index = None;
            self.source_title = source_title;
            self.source_href = None;
            self.unshuffled_order.clear();
            return None;
        }
        let kept = if self.keep_queued {
            self.upcoming_user_entries()
        } else {
            Vec::new()
        };
        let mut context_entries: Vec<QueueEntry> = tracks
            .into_iter()
            .map(|track| QueueEntry {
                entry_id: self.alloc_id(),
                track,
                tier: QueueTier::Context,
                smart: false,
            })
            .collect();
        let at = start_index.min(context_entries.len() - 1);
        let tail = context_entries.split_off(at + 1);
        let mut timeline = Vec::with_capacity(context_entries.len() + kept.len() + tail.len());
        timeline.extend(context_entries);
        timeline.extend(kept);
        timeline.extend(tail);

        self.entries = timeline;
        self.current_index = Some(at);
        self.source_title = source_title;
        self.source_href = None;
        self.unshuffled_order.clear();
        self.mixed_ids.clear();
        if self.shuffle {
            self.apply_shuffle(default_seed());
        }
        self.current_track().cloned()
    }

    /// Starts a single track, keeping upcoming user-queued tracks when `keep_queued` is enabled.
    pub fn play_one_off(&mut self, track: Track, source_title: String) -> Track {
        let kept = if self.keep_queued {
            self.upcoming_user_entries()
        } else {
            Vec::new()
        };
        let first = QueueEntry {
            entry_id: self.alloc_id(),
            track: track.clone(),
            tier: QueueTier::Context,
            smart: false,
        };
        self.entries = Vec::with_capacity(1 + kept.len());
        self.entries.push(first);
        self.entries.extend(kept);
        self.current_index = Some(0);
        self.source_title = source_title;
        self.source_href = None;
        self.unshuffled_order.clear();
        self.mixed_ids.clear();
        track
    }

    /// Inserts a track into the user queue (`play_next = true` plays right after current;
    /// `play_next = false` appends to the end of the upcoming user-queue block).
    /// Returns `Some(track)` if the queue was previously empty and this becomes the active track.
    pub fn enqueue(&mut self, track: Track, play_next: bool) -> Option<Track> {
        let entry = QueueEntry {
            entry_id: self.alloc_id(),
            track: track.clone(),
            tier: QueueTier::User,
            smart: false,
        };
        if self.entries.is_empty() || self.current_index.is_none() {
            self.entries.clear();
            self.entries.push(entry);
            self.current_index = Some(0);
            if self.source_title.is_empty() {
                self.source_title = "Queue".into();
            }
            return Some(track);
        }
        let cur = self.current_index.unwrap();
        let start = (cur + 1).min(self.entries.len());
        let insert_at = if play_next {
            start
        } else if self.play_next_in_order {
            let mut i = start;
            while i < self.entries.len() && self.entries[i].tier == QueueTier::User {
                i += 1;
            }
            i
        } else {
            self.entries.len()
        };
        self.entries.insert(insert_at, entry);
        None
    }

    /// Jumps to `target_index` using the gated `queue::timeline::compute_jump_order` semantics
    /// (preserving crossed user-queued items when jumping forward into context).
    pub fn jump(&mut self, target_index: usize) -> Option<Track> {
        let cur = self.current_index?;
        if target_index >= self.entries.len() {
            return None;
        }
        let tiers: Vec<String> = self
            .entries
            .iter()
            .map(|e| e.tier.as_str().to_string())
            .collect();
        let plan = compute_jump_order(tiers, cur as f64, target_index as f64)
            .ok()
            .flatten()?;
        let new_index = plan["newIndex"].as_f64()? as usize;
        let is_pure_seek = plan["isPureSeek"].as_bool().unwrap_or(false);
        let promote_target = plan["promoteTarget"].as_bool().unwrap_or(false);

        if !is_pure_seek {
            let order = plan["order"].as_array()?;
            let mut reordered = Vec::with_capacity(order.len());
            for v in order {
                let idx = v.as_f64()? as usize;
                let mut entry = self.entries[idx].clone();
                if idx == target_index && promote_target {
                    entry.tier = QueueTier::Context;
                }
                reordered.push(entry);
            }
            self.entries = reordered;
        }
        self.current_index = Some(new_index);
        self.current_track().cloned()
    }

    /// Removes the entry at `index`. Returns `Some(QueueStep)` only if playback must change
    /// (because the currently playing entry was removed).
    pub fn remove(&mut self, index: usize) -> Option<QueueStep> {
        if index >= self.entries.len() {
            return None;
        }
        let removed_id = self.entries.remove(index).entry_id;
        self.unshuffled_order.retain(|id| id != &removed_id);
        self.mixed_ids.remove(&removed_id);

        let cur = self.current_index?;
        if index < cur {
            self.current_index = Some(cur - 1);
            None
        } else if index > cur {
            None
        } else if self.entries.is_empty() {
            self.current_index = None;
            Some(QueueStep::Stop)
        } else {
            let next_idx = index.min(self.entries.len() - 1);
            self.current_index = Some(next_idx);
            Some(QueueStep::Play {
                track: self.entries[next_idx].track.clone(),
                index: next_idx,
            })
        }
    }

    pub fn next(&mut self, auto_advance: bool) -> QueueStep {
        let Some(cur) = self.current_index else {
            return QueueStep::Stop;
        };
        if self.entries.is_empty() {
            self.current_index = None;
            return QueueStep::Stop;
        }
        if auto_advance && self.repeat == RepeatMode::One {
            return QueueStep::RestartCurrent;
        }
        if cur + 1 < self.entries.len() {
            let next_idx = cur + 1;
            self.current_index = Some(next_idx);
            return QueueStep::Play {
                track: self.entries[next_idx].track.clone(),
                index: next_idx,
            };
        }
        if self.repeat == RepeatMode::All {
            self.current_index = Some(0);
            return QueueStep::Play {
                track: self.entries[0].track.clone(),
                index: 0,
            };
        }
        QueueStep::Stop
    }

    pub fn previous(&mut self, position_sec: f64) -> QueueStep {
        let Some(cur) = self.current_index else {
            return QueueStep::Stop;
        };
        if self.entries.is_empty() {
            self.current_index = None;
            return QueueStep::Stop;
        }
        if position_sec > BACK_RESTARTS_AFTER_SEC {
            return QueueStep::RestartCurrent;
        }
        if cur > 0 {
            let prev_idx = cur - 1;
            self.current_index = Some(prev_idx);
            return QueueStep::Play {
                track: self.entries[prev_idx].track.clone(),
                index: prev_idx,
            };
        }
        if self.repeat == RepeatMode::All {
            let last = self.entries.len() - 1;
            self.current_index = Some(last);
            return QueueStep::Play {
                track: self.entries[last].track.clone(),
                index: last,
            };
        }
        QueueStep::RestartCurrent
    }

    pub fn cycle_repeat(&mut self) -> RepeatMode {
        self.repeat = self.repeat.next();
        self.repeat
    }

    pub fn toggle_shuffle(&mut self) -> bool {
        self.toggle_shuffle_with_seed(default_seed())
    }

    pub fn toggle_shuffle_with_seed(&mut self, seed: u64) -> bool {
        if self.smart_shuffle_enabled {
            self.cycle_shuffle_with_seed(seed);
            return self.shuffle;
        }
        self.shuffle = !self.shuffle;
        self.smart_shuffle = false;
        if self.shuffle {
            self.apply_shuffle(seed);
        } else {
            self.drop_mixed();
            self.restore_unshuffled();
        }
        self.shuffle
    }

    /// 3-state shuffle cycle when Smart Shuffle is enabled: Off -> On -> Smart -> Off.
    pub fn cycle_shuffle_with_seed(&mut self, seed: u64) -> (bool, bool) {
        if !self.shuffle {
            self.shuffle = true;
            self.smart_shuffle = false;
            self.apply_shuffle(seed);
        } else if !self.smart_shuffle && self.smart_shuffle_enabled {
            self.smart_shuffle = true;
        } else {
            self.shuffle = false;
            self.smart_shuffle = false;
            self.drop_mixed();
            self.restore_unshuffled();
        }
        (self.shuffle, self.smart_shuffle)
    }

    /// Freshly shuffles upcoming context songs without turning shuffle off or moving
    /// manually queued, autoplay, or Smart Shuffle tracks out of their slots.
    pub fn reshuffle_with_seed(&mut self, seed: u64) -> bool {
        let Some(cur) = self.current_index.filter(|_| self.shuffle) else {
            return false;
        };
        let upcoming_start = cur + 1;
        let slots: Vec<usize> = (upcoming_start..self.entries.len())
            .filter(|&i| {
                self.entries[i].tier == QueueTier::Context
                    && !self.mixed_ids.contains(&self.entries[i].entry_id)
            })
            .collect();
        if slots.len() <= 1 {
            return false;
        }
        let tracks: Vec<&Track> = slots.iter().map(|&p| &self.entries[p].track).collect();
        let before: Vec<&Track> = self.entries[..=cur].iter().map(|e| &e.track).collect();
        let order = shuffle_order(self.shuffle_mode, &tracks, &before, seed);
        let snap: Vec<QueueEntry> = slots.iter().map(|&p| self.entries[p].clone()).collect();
        for (slot, src_idx) in slots.into_iter().zip(order) {
            self.entries[slot] = snap[src_idx].clone();
        }
        true
    }

    /// Replaces upcoming non-user songs (radio / autoplay) while keeping the current track
    /// and any manually queued items in place.
    pub fn replace_radio_upcoming(&mut self, tracks: Vec<Track>) {
        let Some(cur) = self.current_index else {
            return;
        };
        let mut kept_user = Vec::new();
        for entry in self.entries.drain(cur + 1..) {
            if entry.tier == QueueTier::User {
                kept_user.push(entry);
            } else {
                self.mixed_ids.remove(&entry.entry_id);
            }
        }
        self.unshuffled_order.clear();
        self.entries.extend(kept_user);
        let current_id = self.entries[cur].track.video_id.clone();
        let mut seen: HashSet<String> = self
            .entries
            .iter()
            .map(|e| e.track.video_id.clone())
            .collect();
        seen.insert(current_id);
        for track in tracks {
            if !seen.insert(track.video_id.clone()) {
                continue;
            }
            let entry_id = self.alloc_id();
            self.entries.push(QueueEntry {
                entry_id,
                track,
                tier: QueueTier::Autoplay,
                smart: false,
            });
        }
    }

    /// Smart Shuffle (ported from Aeri `Queue::mix_in`): interleaves `tracks` into the
    /// upcoming queue while shuffle is on, one after every `smart_interval` songs past
    /// the next track (which may already be loading), skipping duplicates already queued.
    pub fn mix_in(&mut self, tracks: Vec<Track>) -> usize {
        self.mix_in_every(tracks, self.smart_interval)
    }

    /// Same as `mix_in`, using a custom spacing (`1..=10` songs between recommendations).
    pub fn mix_in_every(&mut self, tracks: Vec<Track>, every: usize) -> usize {
        let Some(cur) = self.current_index.filter(|_| self.shuffle) else {
            return 0;
        };
        let step = every.clamp(1, 10);
        let mut have: HashSet<String> = self
            .entries
            .iter()
            .map(|e| e.track.video_id.clone())
            .collect();
        let mut at = cur + 1;
        let mut added = 0;
        for track in tracks {
            if !have.insert(track.video_id.clone()) {
                continue;
            }
            at += step;
            if at > self.entries.len() {
                break;
            }
            let entry_id = self.alloc_id();
            self.mixed_ids.insert(entry_id.clone());
            self.entries.insert(
                at,
                QueueEntry {
                    entry_id,
                    track,
                    tier: QueueTier::Context,
                    smart: true,
                },
            );
            at += 1;
            added += 1;
        }
        added
    }

    /// Whether `entry_id` was inserted by Smart Shuffle (`mix_in`).
    pub fn is_mixed(&self, entry_id: &str) -> bool {
        self.mixed_ids.contains(entry_id)
    }

    /// Removes upcoming Smart Shuffle entries (index > current), keeping already-played
    /// or currently playing mixed tracks in history.
    pub fn drop_mixed(&mut self) -> usize {
        let Some(cur) = self.current_index else {
            let count = self.mixed_ids.len();
            self.mixed_ids.clear();
            return count;
        };
        let mixed = std::mem::take(&mut self.mixed_ids);
        if mixed.is_empty() {
            return 0;
        }
        let mut idx = 0usize;
        let mut removed = Vec::new();
        self.entries.retain(|e| {
            let keep = idx <= cur || !mixed.contains(&e.entry_id);
            if !keep {
                removed.push(e.entry_id.clone());
            }
            idx += 1;
            keep
        });
        if !removed.is_empty() {
            self.unshuffled_order.retain(|id| !removed.contains(id));
        }
        removed.len()
    }

    fn apply_shuffle(&mut self, seed: u64) {
        let Some(cur) = self.current_index else {
            return;
        };
        self.unshuffled_order = self.entries.iter().map(|e| e.entry_id.clone()).collect();
        let upcoming_start = cur + 1;
        if upcoming_start >= self.entries.len() {
            return;
        }
        let ctx_positions: Vec<usize> = (upcoming_start..self.entries.len())
            .filter(|&i| self.entries[i].tier == QueueTier::Context)
            .collect();
        if ctx_positions.len() <= 1 {
            return;
        }
        let ctx_tracks: Vec<&Track> = ctx_positions
            .iter()
            .map(|&p| &self.entries[p].track)
            .collect();
        let before_tracks: Vec<&Track> = self.entries[..=cur].iter().map(|e| &e.track).collect();
        let order = shuffle_order(self.shuffle_mode, &ctx_tracks, &before_tracks, seed);
        let snapshot_ctx: Vec<QueueEntry> = ctx_positions
            .iter()
            .map(|&p| self.entries[p].clone())
            .collect();
        for (slot, src_idx) in ctx_positions.iter().zip(order.into_iter()) {
            self.entries[*slot] = snapshot_ctx[src_idx].clone();
        }
    }

    fn restore_unshuffled(&mut self) {
        let Some(cur) = self.current_index else {
            self.unshuffled_order.clear();
            return;
        };
        let upcoming_start = cur + 1;
        if upcoming_start >= self.entries.len() || self.unshuffled_order.is_empty() {
            self.unshuffled_order.clear();
            return;
        }
        let rank: HashMap<&str, usize> = self
            .unshuffled_order
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i))
            .collect();
        let upcoming = &self.entries[upcoming_start..];
        let mut restored: Vec<f64> = (0..upcoming.len()).map(|i| i as f64).collect();
        restored.sort_by_key(|&i| {
            let id = upcoming[i as usize].entry_id.as_str();
            rank.get(id).copied().unwrap_or(usize::MAX)
        });
        let tiers: Vec<String> = upcoming
            .iter()
            .map(|e| e.tier.as_str().to_string())
            .collect();
        if let Ok(ordered) = sectioned_order(restored, tiers) {
            let rebuilt: Vec<QueueEntry> = ordered
                .into_iter()
                .map(|i| upcoming[i as usize].clone())
                .collect();
            self.entries.splice(upcoming_start.., rebuilt);
        }
        self.unshuffled_order.clear();
    }
    /// Recent tracks up to and including `current_index` for spacing/dithering context.
    pub fn before_tail(&self, n: usize) -> Vec<Track> {
        let Some(cur) = self.current_index else {
            return Vec::new();
        };
        let start = (cur + 1).saturating_sub(n);
        self.entries[start..=cur]
            .iter()
            .map(|e| e.track.clone())
            .collect()
    }

    /// Upcoming `Autoplay` tracks after `current_index` (when at least 2 remain) plus `before_tail`.
    pub fn upcoming_autoplay(&self) -> Option<(Vec<Track>, Vec<Track>)> {
        let cur = self.current_index?;
        let auto: Vec<Track> = self.entries[cur + 1..]
            .iter()
            .filter(|e| e.tier == QueueTier::Autoplay)
            .map(|e| e.track.clone())
            .collect();
        if auto.len() < 2 {
            return None;
        }
        Some((self.before_tail(4), auto))
    }

    /// Replaces upcoming `Autoplay` tracks in-place, preserving `Context` and `User` slots.
    pub fn replace_upcoming_autoplay(&mut self, ordered: Vec<Track>) -> bool {
        let Some(cur) = self.current_index else {
            return false;
        };
        let slots: Vec<usize> = (cur + 1..self.entries.len())
            .filter(|&i| self.entries[i].tier == QueueTier::Autoplay)
            .collect();
        if slots.len() != ordered.len() || slots.len() < 2 {
            return false;
        }
        let changed = slots
            .iter()
            .zip(&ordered)
            .any(|(&slot, t)| self.entries[slot].track.video_id != t.video_id);
        if !changed {
            return false;
        }
        for (slot, track) in slots.into_iter().zip(ordered) {
            self.entries[slot].track = track;
        }
        true
    }
}

fn default_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5EED_CAFE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::types::ArtistRef;

    fn track(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Track {id}"),
            artists: vec![ArtistRef {
                name: "Artist".into(),
                id: None,
            }],
            album: None,
            duration_sec: Some(180),
            explicit: false,
            thumbnail: None,
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }

    #[test]
    fn album_plays_end_to_end_and_respects_repeat() {
        let mut q = QueueState::new();
        let first = q
            .play_context(vec![track("a"), track("b"), track("c")], 0, "Album".into())
            .unwrap();
        assert_eq!(first.video_id, "a");
        assert!(q.has_next());

        assert_eq!(
            q.next(true),
            QueueStep::Play {
                track: track("b"),
                index: 1
            }
        );
        assert_eq!(
            q.next(true),
            QueueStep::Play {
                track: track("c"),
                index: 2
            }
        );
        assert!(!q.has_next());
        assert_eq!(q.next(true), QueueStep::Stop);

        // Repeat All wraps back to track 0.
        assert_eq!(q.cycle_repeat(), RepeatMode::All);
        assert!(q.has_next());
        assert_eq!(
            q.next(true),
            QueueStep::Play {
                track: track("a"),
                index: 0
            }
        );

        // Repeat One restarts on auto-advance, but manual skip still advances.
        assert_eq!(q.cycle_repeat(), RepeatMode::One);
        assert_eq!(q.next(true), QueueStep::RestartCurrent);
        assert_eq!(
            q.next(false),
            QueueStep::Play {
                track: track("b"),
                index: 1
            }
        );
    }

    #[test]
    fn previous_restarts_after_ten_seconds_and_steps_back_before() {
        let mut q = QueueState::new();
        q.play_context(vec![track("a"), track("b")], 1, "Album".into());

        assert_eq!(q.previous(12.0), QueueStep::RestartCurrent);
        assert_eq!(
            q.previous(3.0),
            QueueStep::Play {
                track: track("a"),
                index: 0
            }
        );
        assert_eq!(q.previous(0.0), QueueStep::RestartCurrent);
    }

    #[test]
    fn enqueue_and_jump_preserve_user_queue() {
        let mut q = QueueState::new();
        q.play_context(vec![track("a"), track("b"), track("c")], 0, "Album".into());
        assert!(q.enqueue(track("u1"), true).is_none());
        assert!(q.enqueue(track("u2"), false).is_none());

        let ids: Vec<String> = q
            .snapshot()
            .entries
            .into_iter()
            .map(|e| e.track.video_id)
            .collect();
        assert_eq!(ids, vec!["a", "u1", "u2", "b", "c"]);

        // Jumping past user-queued tracks to context track "b" keeps u1, u2 right after "b".
        let jumped = q.jump(3).unwrap();
        assert_eq!(jumped.video_id, "b");
        let after_jump: Vec<String> = q
            .snapshot()
            .entries
            .into_iter()
            .map(|e| e.track.video_id)
            .collect();
        assert_eq!(after_jump, vec!["a", "b", "u1", "u2", "c"]);
        assert_eq!(q.current_index(), Some(1));
    }

    #[test]
    fn shuffle_permutes_upcoming_context_and_restores_order() {
        let mut q = QueueState::new();
        q.play_context(
            vec![track("a"), track("b"), track("c"), track("d")],
            0,
            "Album".into(),
        );
        assert!(q.toggle_shuffle_with_seed(42));
        let shuffled: Vec<_> = q
            .snapshot()
            .entries
            .iter()
            .map(|e| e.track.video_id.clone())
            .collect();
        assert_eq!(shuffled[0], "a");
        assert_ne!(shuffled, vec!["a", "b", "c", "d"]);

        assert!(!q.toggle_shuffle_with_seed(42));
        let restored: Vec<_> = q
            .snapshot()
            .entries
            .iter()
            .map(|e| e.track.video_id.clone())
            .collect();
        assert_eq!(restored, vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn removing_current_track_advances_cleanly() {
        let mut q = QueueState::new();
        q.play_context(vec![track("a"), track("b")], 0, "Album".into());
        assert_eq!(
            q.remove(0),
            Some(QueueStep::Play {
                track: track("b"),
                index: 0
            })
        );
        assert_eq!(q.remove(0), Some(QueueStep::Stop));
        assert_eq!(q.current_index(), None);
    }

    #[test]
    fn autoplay_append_and_clear_preserves_current_track() {
        let mut q = QueueState::new();
        q.play_one_off(track("seed"), "Search".into());
        assert_eq!(q.remaining_after_current(), 0);

        q.append_autoplay(vec![track("a1"), track("a2")]);
        assert_eq!(q.remaining_after_current(), 2);
        assert_eq!(q.snapshot().entries[1].tier, QueueTier::Autoplay);

        // Advance onto a1, then clear autoplay: a1 (current) stays, a2 (upcoming) is removed.
        assert!(matches!(q.next(true), QueueStep::Play { index: 1, .. }));
        q.clear_autoplay();
        let ids: Vec<String> = q
            .snapshot()
            .entries
            .into_iter()
            .map(|e| e.track.video_id)
            .collect();
        assert_eq!(ids, vec!["seed", "a1"]);
        assert_eq!(q.current_index(), Some(1));
    }

    #[test]
    fn smart_shuffle_mix_in_and_drop_mixed() {
        let mut q = QueueState::new();
        let ctx: Vec<Track> = (0..10).map(|i| track(&format!("c{i}"))).collect();
        q.play_context(ctx, 0, "Playlist".into());

        // No-op while shuffle is off.
        assert_eq!(q.mix_in(vec![track("m1"), track("m2")]), 0);

        q.toggle_shuffle_with_seed(7);
        // c0 is already in queue so it is skipped; m1 at 4, m2 at 8, m3 at 12.
        assert_eq!(q.mix_in(vec![track("c0"), track("m1"), track("m2"), track("m3"), track("m4")]), 3);
        let snap = q.snapshot();
        assert_eq!(snap.entries.len(), 13);
        assert_eq!(snap.entries[4].track.video_id, "m1");
        assert!(q.is_mixed(&snap.entries[4].entry_id));
        assert_eq!(snap.entries[8].track.video_id, "m2");
        assert!(q.is_mixed(&snap.entries[8].entry_id));
        assert_eq!(snap.entries[12].track.video_id, "m3");
        assert!(q.is_mixed(&snap.entries[12].entry_id));

        // Turning shuffle off drops upcoming mixed tracks and restores original order.
        q.toggle_shuffle_with_seed(7);
        let restored: Vec<String> = q
            .snapshot()
            .entries
            .into_iter()
            .map(|e| e.track.video_id)
            .collect();
        let expected: Vec<String> = (0..10).map(|i| format!("c{i}")).collect();
        assert_eq!(restored, expected);
    }

    #[test]
    fn drop_mixed_keeps_current_or_played_mixed_track() {
        let mut q = QueueState::new();
        let ctx: Vec<Track> = (0..6).map(|i| track(&format!("c{i}"))).collect();
        q.play_context(ctx, 0, "Playlist".into());
        q.toggle_shuffle_with_seed(11);
        assert_eq!(q.mix_in(vec![track("m1")]), 1);

        // Advance onto m1 at index 4, then drop_mixed must keep it.
        for _ in 0..4 {
            assert!(matches!(q.next(true), QueueStep::Play { .. }));
        }
        assert_eq!(q.current_track().unwrap().video_id, "m1");
        assert_eq!(q.drop_mixed(), 0);
        assert_eq!(q.current_track().unwrap().video_id, "m1");
    }

    #[test]
    fn keep_queued_false_drops_user_entries_on_new_context() {
        let mut q = QueueState::new();
        q.set_keep_queued(false);
        q.play_context(vec![track("a"), track("b")], 0, "First".into());
        assert!(q.enqueue(track("u1"), true).is_none());
        q.play_context(vec![track("x"), track("y")], 0, "Second".into());
        let ids: Vec<String> = q
            .snapshot()
            .entries
            .into_iter()
            .map(|e| e.track.video_id)
            .collect();
        assert_eq!(ids, vec!["x", "y"]);
    }

    #[test]
    fn play_next_in_order_false_appends_to_end_of_queue() {
        let mut q = QueueState::new();
        q.set_play_next_in_order(false);
        q.play_context(vec![track("a"), track("b"), track("c")], 0, "Album".into());
        assert!(q.enqueue(track("u1"), false).is_none());
        let ids: Vec<String> = q
            .snapshot()
            .entries
            .into_iter()
            .map(|e| e.track.video_id)
            .collect();
        assert_eq!(ids, vec!["a", "b", "c", "u1"]);
    }

    #[test]
    fn true_random_shuffle_mode_permutes_upcoming_context() {
        let mut q = QueueState::new();
        q.set_shuffle_mode(ShuffleMode::TrueRandom);
        let ctx: Vec<Track> = (0..6).map(|i| track(&format!("t{i}"))).collect();
        q.play_context(ctx, 0, "Album".into());
        assert!(q.toggle_shuffle_with_seed(99));
        let mut ids: Vec<String> = q
            .snapshot()
            .entries
            .into_iter()
            .map(|e| e.track.video_id)
            .collect();
        assert_eq!(ids[0], "t0");
        assert_ne!(ids, vec!["t0", "t1", "t2", "t3", "t4", "t5"]);
        ids.sort();
        assert_eq!(ids, vec!["t0", "t1", "t2", "t3", "t4", "t5"]);
    }

    #[test]
    fn smart_shuffle_three_state_cycle_and_interval_clamp() {
        let mut q = QueueState::new();
        q.set_smart_shuffle_enabled(true);
        q.set_smart_interval(0);
        assert_eq!(q.smart_interval(), 1);
        q.set_smart_interval(99);
        assert_eq!(q.smart_interval(), 10);

        let ctx: Vec<Track> = (0..8).map(|i| track(&format!("c{i}"))).collect();
        q.play_context(ctx, 0, "Playlist".into());
        assert_eq!(q.cycle_shuffle_with_seed(1), (true, false));
        assert_eq!(q.cycle_shuffle_with_seed(1), (true, true));
        assert_eq!(q.mix_in_every(vec![track("r1"), track("r2")], 2), 2);
        let snap = q.snapshot();
        assert!(snap.entries[3].smart);
        assert!(snap.entries[6].smart);
        // Reshuffle keeps smart slots fixed in place.
        assert!(q.reshuffle_with_seed(77));
        let after = q.snapshot();
        assert_eq!(after.entries[3].track.video_id, "r1");
        assert_eq!(after.entries[6].track.video_id, "r2");
        assert_eq!(q.cycle_shuffle_with_seed(1), (false, false));
    }

    #[test]
    fn replace_radio_upcoming_keeps_current_and_user_entries() {
        let mut q = QueueState::new();
        q.play_context(vec![track("cur")], 0, "Radio".into());
        q.append_autoplay(vec![track("old1"), track("old2")]);
        q.enqueue(track("u1"), true);
        q.replace_radio_upcoming(vec![track("cur"), track("u1"), track("new1"), track("new2")]);
        let ids: Vec<String> = q
            .snapshot()
            .entries
            .into_iter()
            .map(|e| e.track.video_id)
            .collect();
        assert_eq!(ids, vec!["cur", "u1", "new1", "new2"]);
    }
}
