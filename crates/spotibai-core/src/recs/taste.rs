//! A personal taste model built only from local listening, in the spirit of
//! Last.fm scrobbles and ListenBrainz co-listens. It re-ranks autoplay
//! candidates so the next song follows what this user finishes, skips and
//! plays together.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::catalog::types::Track;
use crate::stats::{PlayRecord, main_artist};

use super::matching::normalize;

const HOUR_MS: i64 = 3600 * 1000;
const DAY_MS: i64 = 24 * HOUR_MS;
/// Plays lose half their weight every 30 days.
const HALF_LIFE_MS: f64 = 30.0 * DAY_MS as f64;
/// Under this much listening, a play that did not finish counts as a skip.
const SKIP_MS: i64 = 30_000;
/// A gap longer than this between plays starts a new listening session.
const SESSION_GAP_MS: i64 = 30 * 60 * 1000;
/// Songs heard this recently are not offered again.
const REPEAT_GAP_MS: i64 = 6 * HOUR_MS;

/// Score weights. The source's own order stays the strongest single signal.
const W_ORDER: f64 = 1.0;
const W_ARTIST: f64 = 0.8;
const W_COLISTEN: f64 = 0.6;
const W_SKIPPY_ARTIST: f64 = 0.7;
/// Co-listen weight (0..1 of an artist's strongest pairing) that joins two artists in one mix.
const CLUSTER_MIN: f64 = 0.3;
/// Minimum songs between repeats of the same artist when avoidable (Opentune `ARTIST_GAP`).
const ARTIST_GAP: usize = 3;
/// Maximum score below the top candidate a spaced pick may sit (Opentune `SLACK`).
const SPACING_SLACK: f64 = 0.45;
/// Fewer familiar candidates than this and the familiarity filter is skipped.
const MIN_FAMILIAR: usize = 5;
/// Affinity (0..1 of the favourite artist) an artist needs to count as the user's taste.
const MIN_AFFINITY: f64 = 0.15;
/// Deezer rank under which a song counts as obscure.
const MIN_POPULAR_RANK: u64 = 200_000;

#[derive(Default)]
pub struct TasteProfile {
    /// Decayed listening weight per artist, 0..1 relative to the favourite.
    artist_affinity: HashMap<String, f64>,
    /// Share of an artist's plays that were skips, for artists with 3+ plays.
    artist_skip_rate: HashMap<String, f64>,
    /// Songs skipped twice or more and never finished.
    disliked: HashSet<String>,
    /// Songs heard in the last few hours.
    recent: HashSet<String>,
    /// Songs this user finished at least once or liked.
    known: HashSet<String>,
    /// For each artist: other artists heard in the same sessions, with weight.
    colisten_artists: HashMap<String, HashMap<String, f64>>,
    /// For each artist: songs heard in the same sessions (its own included), with weight.
    colisten_tracks: HashMap<String, HashMap<String, (f64, Track)>>,
}

impl TasteProfile {
    /// `history` must be ordered oldest first, as `list_play_records` returns it.
    pub fn build(history: &[PlayRecord], liked: &[Track], now_ms: i64) -> Self {
        let mut profile = Self::default();
        let mut plays: HashMap<String, (u32, u32)> = HashMap::new();
        let mut track_stats: HashMap<&str, (u32, bool)> = HashMap::new();

        for record in history {
            let artist = artist_key(&record.track);
            let skipped = is_skip(record);
            let entry = plays.entry(artist.clone()).or_default();
            entry.0 += 1;
            entry.1 += u32::from(skipped);
            let track = track_stats.entry(&record.track.video_id).or_default();
            track.0 += u32::from(skipped);
            track.1 |= !skipped;
            if !skipped {
                *profile.artist_affinity.entry(artist).or_default() += decay(now_ms - record.played_at);
            }
            if now_ms - record.played_at < REPEAT_GAP_MS {
                profile.recent.insert(record.track.video_id.clone());
            }
        }
        for track in liked {
            *profile.artist_affinity.entry(artist_key(track)).or_default() += 2.0;
            profile.known.insert(track.video_id.clone());
        }
        normalize_max(&mut profile.artist_affinity);
        profile.artist_skip_rate = plays
            .into_iter()
            .filter(|(_, (total, _))| *total >= 3)
            .map(|(artist, (total, skips))| (artist, f64::from(skips) / f64::from(total)))
            .collect();
        profile.known.extend(track_stats.iter().filter(|(_, (_, finished))| *finished).map(|(id, _)| (*id).to_owned()));
        profile.disliked = track_stats
            .into_iter()
            .filter(|(_, (skips, finished))| *skips >= 2 && !finished)
            .map(|(id, _)| id.to_owned())
            .collect();

        for session in sessions(history) {
            let kept: Vec<&PlayRecord> = session.into_iter().filter(|r| !is_skip(r)).collect();
            let artists: HashSet<String> = kept.iter().map(|r| artist_key(&r.track)).collect();
            let weight = decay(now_ms - kept.last().map_or(now_ms, |r| r.played_at));
            for artist in &artists {
                let co = profile.colisten_artists.entry(artist.clone()).or_default();
                for other in artists.iter().filter(|other| *other != artist) {
                    *co.entry(other.clone()).or_default() += weight;
                }
                let songs = profile.colisten_tracks.entry(artist.clone()).or_default();
                for record in &kept {
                    let song = songs
                        .entry(record.track.video_id.clone())
                        .or_insert_with(|| (0.0, record.track.clone()));
                    song.0 += weight;
                }
            }
        }
        for co in profile.colisten_artists.values_mut() {
            normalize_max(co);
        }
        profile
    }

    /// Whether the artist named `name` is a real part of this user's taste: at least
    /// `MIN_AFFINITY` of the favourite's weight, so one stray play does not count.
    pub fn plays_artist(&self, name: &str) -> bool {
        self.artist_affinity.get(&normalize(name)).is_some_and(|a| *a >= MIN_AFFINITY)
    }

    /// Keeps candidates this user knows, by an artist they play, or by an artist heard
    /// alongside the seed's. Returns all of them when fewer than `MIN_FAMILIAR` qualify.
    pub fn keep_familiar(&self, seed: &Track, candidates: Vec<Track>) -> Vec<Track> {
        let seed_artist = artist_key(seed);
        let co = self.colisten_artists.get(&seed_artist);
        let is_familiar = |t: &Track| {
            let artist = artist_key(t);
            artist == seed_artist
                || self.known.contains(&t.video_id)
                || self.artist_affinity.contains_key(&artist)
                || co.is_some_and(|c| c.contains_key(&artist))
        };
        let familiar = candidates.iter().filter(|t| is_familiar(t)).count();
        if familiar < MIN_FAMILIAR {
            return candidates;
        }
        candidates.into_iter().filter(is_familiar).collect()
    }

    /// Moves songs `ranks` shows to be obscure (under `MIN_POPULAR_RANK`) behind the rest,
    /// keeping order otherwise. Songs without a rank, and songs this user knows, stay put.
    pub fn favour_popular(&self, tracks: Vec<Track>, ranks: &HashMap<String, u64>) -> Vec<Track> {
        let (obscure, rest): (Vec<Track>, Vec<Track>) = tracks.into_iter().partition(|t| {
            !self.known.contains(&t.video_id) && ranks.get(&t.video_id).is_some_and(|r| *r < MIN_POPULAR_RANK)
        });
        rest.into_iter().chain(obscure).collect()
    }

    /// Orders `candidates` (best first, as the source ranked them) for a queue
    /// that follows `seed` and drops songs this user skips or just heard. Familiar
    /// songs lead: candidates this user knows, then songs from history played in
    /// the same sessions as the seed's artist. Unknown candidates only come after.
    pub fn rerank(&self, seed: &Track, candidates: Vec<Track>) -> Vec<Track> {
        self.rerank_after(seed, candidates, &[])
    }

    /// Like `rerank`, also spacing artists (`ARTIST_GAP`) and albums against `before`.
    pub fn rerank_after(&self, seed: &Track, candidates: Vec<Track>, before: &[Track]) -> Vec<Track> {
        let seed_artist = artist_key(seed);
        let co = self.colisten_artists.get(&seed_artist);
        let total = candidates.len().max(1) as f64;
        let mut pool: Vec<(f64, Track)> = candidates
            .into_iter()
            .enumerate()
            .filter(|(_, t)| self.is_eligible(&t.video_id))
            .map(|(i, track)| {
                let tier_bonus = if self.known.contains(&track.video_id) {
                    2.0
                } else {
                    0.0
                };
                let score = tier_bonus + self.score_track(&track, 1.0 - i as f64 / total, co);
                (score, track)
            })
            .collect();

        let mut taken: HashSet<String> = pool.iter().map(|(_, t)| t.video_id.clone()).collect();
        taken.insert(seed.video_id.clone());
        let recalls: Vec<(f64, Track)> = self
            .colisten_tracks
            .get(&seed_artist)
            .into_iter()
            .flat_map(|songs| songs.values())
            .filter(|(_, t)| self.is_eligible(&t.video_id) && !taken.contains(&t.video_id))
            .map(|(w, t)| {
                let score = 1.0 + w + self.score_track(t, 0.5, co);
                (score, t.clone())
            })
            .collect();
        pool.extend(recalls);
        sequence_spaced(pool, before)
    }

    /// Reorders already-queued `upcoming` autoplay tracks after a skip (preserving count).
    pub fn steer_upcoming(&self, seed: &Track, upcoming: Vec<Track>, before: &[Track]) -> Vec<Track> {
        if upcoming.len() < 2 {
            return upcoming;
        }
        let seed_artist = artist_key(seed);
        let co = self.colisten_artists.get(&seed_artist);
        let total = upcoming.len() as f64;
        let pool: Vec<(f64, Track)> = upcoming
            .into_iter()
            .enumerate()
            .map(|(i, track)| {
                let tier_bonus = if self.disliked.contains(&track.video_id) {
                    -2.0
                } else if self.known.contains(&track.video_id) {
                    1.0
                } else {
                    0.0
                };
                let score = tier_bonus + self.score_track(&track, 1.0 - i as f64 / total, co);
                (score, track)
            })
            .collect();
        sequence_spaced(pool, before)
    }

    fn score_track(
        &self,
        track: &Track,
        order_prior: f64,
        co: Option<&HashMap<String, f64>>,
    ) -> f64 {
        let artist = artist_key(track);
        W_ORDER * order_prior
            + W_ARTIST * self.artist_affinity.get(&artist).copied().unwrap_or(0.0)
            + W_COLISTEN * co.and_then(|c| c.get(&artist)).copied().unwrap_or(0.0)
            - W_SKIPPY_ARTIST * self.artist_skip_rate.get(&artist).copied().unwrap_or(0.0)
    }

    fn is_eligible(&self, video_id: &str) -> bool {
        !self.disliked.contains(video_id) && !self.recent.contains(video_id)
    }

    /// Up to `count` groups of artist keys (normalized names) for Daily Mixes. Each
    /// group starts from the best-loved artist not yet grouped and takes up to
    /// `size - 1` of its strongest co-listened artists that are also loved.
    pub fn artist_clusters(&self, count: usize, size: usize) -> Vec<Vec<String>> {
        let mut ranked: Vec<(&String, f64)> = self.artist_affinity.iter().map(|(a, w)| (a, *w)).collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let mut taken: HashSet<&String> = HashSet::new();
        let mut out = Vec::new();
        for (seed, _) in ranked {
            if out.len() == count {
                break;
            }
            if !taken.insert(seed) {
                continue;
            }
            let mut near: Vec<(&String, f64)> = self
                .colisten_artists
                .get(seed)
                .into_iter()
                .flatten()
                .filter(|(a, w)| **w >= CLUSTER_MIN && !taken.contains(a) && self.artist_affinity.contains_key(*a))
                .map(|(a, w)| (a, *w))
                .collect();
            near.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            let mut group = vec![seed.clone()];
            for (artist, _) in near.into_iter().take(size.saturating_sub(1)) {
                taken.insert(artist);
                group.push(artist.clone());
            }
            out.push(group);
        }
        out
    }

    pub fn is_disliked(&self, video_id: &str) -> bool {
        self.disliked.contains(video_id)
    }
}

fn sequence_spaced(mut pool: Vec<(f64, Track)>, before: &[Track]) -> Vec<Track> {
    pool.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.video_id.cmp(&b.1.video_id)));
    let mut recent: VecDeque<String> = before
        .iter()
        .rev()
        .take(ARTIST_GAP - 1)
        .map(artist_key)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let mut last_album = before.last().and_then(album_key);
    let mut out = Vec::with_capacity(pool.len());

    while !pool.is_empty() {
        let best_score = pool[0].0;
        let keeps = |t: &Track, gap: usize| {
            let artist = artist_key(t);
            let artist_ok = recent.iter().rev().take(gap).all(|r| r != &artist);
            let album_ok = album_key(t).is_none_or(|a| last_album.as_ref() != Some(&a));
            artist_ok && album_ok
        };
        let pick_idx = pool
            .iter()
            .take_while(|(s, _)| *s >= best_score - SPACING_SLACK)
            .position(|(_, t)| keeps(t, ARTIST_GAP - 1))
            .or_else(|| {
                pool.iter()
                    .take_while(|(s, _)| *s >= best_score - SPACING_SLACK)
                    .position(|(_, t)| keeps(t, 1))
            })
            .unwrap_or(0);
        let (_, song) = pool.remove(pick_idx);
        let artist = artist_key(&song);
        if recent.len() == ARTIST_GAP - 1 {
            recent.pop_front();
        }
        recent.push_back(artist);
        last_album = album_key(&song);
        out.push(song);
    }
    out
}

fn album_key(track: &Track) -> Option<String> {
    let name = track.album.as_ref()?.name.as_str();
    let norm = normalize(name);
    (!norm.is_empty()).then_some(norm)
}

pub(super) fn artist_key(track: &Track) -> String {
    normalize(main_artist(track))
}

/// Old history (listened_ms 0) has no listen time, so it never counts as a skip.
pub(super) fn is_skip(record: &PlayRecord) -> bool {
    !record.completed && record.listened_ms > 0 && record.listened_ms < SKIP_MS
}

fn decay(age_ms: i64) -> f64 {
    0.5_f64.powf(age_ms.max(0) as f64 / HALF_LIFE_MS)
}

fn normalize_max(scores: &mut HashMap<String, f64>) {
    let max = scores.values().copied().fold(0.0, f64::max);
    if max > 0.0 {
        scores.values_mut().for_each(|v| *v /= max);
    }
}

/// Splits history into listening sessions at gaps longer than `SESSION_GAP_MS`.
fn sessions(history: &[PlayRecord]) -> Vec<Vec<&PlayRecord>> {
    let mut out: Vec<Vec<&PlayRecord>> = Vec::new();
    for record in history {
        match out.last_mut() {
            Some(session) if session.last().is_some_and(|prev| record.played_at - prev.played_at <= SESSION_GAP_MS) => {
                session.push(record)
            }
            _ => out.push(vec![record]),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::types::ArtistRef;

    const NOW: i64 = 100 * DAY_MS;

    fn track(id: &str, artist: &str) -> Track {
        Track {
            video_id: id.into(),
            title: id.into(),
            artists: vec![ArtistRef { name: artist.into(), id: None }],
            album: None,
            duration_sec: None,
            explicit: false,
            thumbnail: None,
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }

    fn play(id: &str, artist: &str, at: i64, listened_ms: i64) -> PlayRecord {
        PlayRecord {
            id: 0,
            track: track(id, artist),
            played_at: at,
            listened_ms,
            completed: listened_ms >= 120_000,
            context: None,
        }
    }

    fn ids(tracks: &[Track]) -> Vec<&str> {
        tracks.iter().map(|t| t.video_id.as_str()).collect()
    }

    #[test]
    fn favours_loved_and_colistened_artists_over_skipped_ones() {
        let day = 10 * DAY_MS;
        let history = vec![
            // A session: Seed with Friend.
            play("s1", "Seed", day, 200_000),
            play("f1", "Friend", day + 60_000, 200_000),
            // Skippy gets skipped again and again.
            play("k1", "Skippy", day + 2 * DAY_MS, 5_000),
            play("k2", "Skippy", day + 2 * DAY_MS + 60_000, 5_000),
            play("k1", "Skippy", day + 2 * DAY_MS + 120_000, 5_000),
        ];
        let profile = TasteProfile::build(&history, &[], NOW);
        let candidates = vec![track("k3", "Skippy"), track("x1", "Stranger"), track("f2", "Friend")];
        let ranked = profile.rerank(&track("s2", "Seed"), candidates);
        // History from Seed's sessions leads; new songs follow, loved artists before skipped ones.
        assert_eq!(ids(&ranked), ["f1", "s1", "f2", "x1", "k3"]);
    }

    #[test]
    fn drops_disliked_and_just_heard_songs() {
        let history = vec![
            play("bad", "A", DAY_MS, 3_000),
            play("bad", "A", DAY_MS + 60_000, 3_000),
            play("fresh", "B", NOW - HOUR_MS, 200_000),
        ];
        let profile = TasteProfile::build(&history, &[], NOW);
        let ranked = profile.rerank(&track("seed", "C"), vec![track("bad", "A"), track("fresh", "B"), track("ok", "D")]);
        assert_eq!(ids(&ranked), ["ok"]);
    }

    #[test]
    fn recalls_songs_played_alongside_the_seed_artist_before_new_ones() {
        let day = 10 * DAY_MS;
        let history = vec![
            play("s1", "Seed", day, 200_000),
            play("old", "Pal", day + 60_000, 200_000),
            // A new session long after: not co-listened with Seed.
            play("other", "Nobody", day + DAY_MS, 200_000),
        ];
        let profile = TasteProfile::build(&history, &[], NOW);
        let candidates = vec![track("c1", "X"), track("c2", "Y"), track("c3", "Z")];
        let ranked = profile.rerank(&track("s2", "Seed"), candidates);
        assert_eq!(ids(&ranked), ["old", "s1", "c1", "c2", "c3"]);
    }

    #[test]
    fn keeps_only_familiar_artists_when_enough_qualify() {
        let liked: Vec<Track> = (0..5).map(|i| track(&format!("l{i}"), &format!("Fav{i}"))).collect();
        let profile = TasteProfile::build(&[], &liked, NOW);
        let mut candidates: Vec<Track> = (0..5).map(|i| track(&format!("n{i}"), &format!("Fav{i}"))).collect();
        candidates.push(track("stranger", "Nobody"));
        let kept = profile.keep_familiar(&track("seed", "S"), candidates.clone());
        assert_eq!(kept.len(), 5);
        assert!(!ids(&kept).contains(&"stranger"));

        let few = vec![candidates[0].clone(), track("stranger", "Nobody")];
        assert_eq!(profile.keep_familiar(&track("seed", "S"), few).len(), 2);
    }

    #[test]
    fn plays_artist_matches_liked_artists_ignoring_case_and_accents() {
        let liked: Vec<Track> = (0..5).map(|i| track(&format!("l{i}"), "Moira Dela Torre")).collect();
        let history = vec![play("p", "Taylor Swift", NOW, 200_000)];
        let profile = TasteProfile::build(&history, &liked, NOW);
        assert!(profile.plays_artist("moira dela torre"));
        assert!(!profile.plays_artist("Taylor Swift"), "one stray play is not taste");
        assert!(!profile.plays_artist("Nobody"));
    }

    #[test]
    fn obscure_songs_move_behind_popular_and_unranked_ones() {
        let profile = TasteProfile::build(&[], &[track("mine", "M")], NOW);
        let ranks = HashMap::from([("deep".to_owned(), 5_000), ("hit".to_owned(), 900_000), ("mine".to_owned(), 10)]);
        let tracks = vec![track("deep", "A"), track("hit", "B"), track("mine", "M"), track("unranked", "C")];
        assert_eq!(ids(&profile.favour_popular(tracks, &ranks)), ["hit", "mine", "unranked", "deep"]);
    }

    #[test]
    fn known_candidates_jump_ahead_of_new_ones() {
        let history = vec![play("heard", "Z", DAY_MS, 200_000)];
        let profile = TasteProfile::build(&history, &[track("loved", "Y")], NOW);
        let candidates = vec![track("new", "X"), track("loved", "Y"), track("heard", "Z")];
        let ranked = profile.rerank(&track("seed", "S"), candidates);
        assert_eq!(&ids(&ranked)[2..], ["new"]);
    }

    #[test]
    fn clusters_group_artists_heard_together() {
        let day = 10 * DAY_MS;
        let history = vec![
            // Session 1: A (twice) with B. Session 2, a day later: D then C, so C is the more recent.
            play("a1", "A", day, 200_000),
            play("a2", "A", day + 60_000, 200_000),
            play("b1", "B", day + 120_000, 200_000),
            play("d1", "D", day + DAY_MS, 200_000),
            play("c1", "C", day + DAY_MS + 60_000, 200_000),
        ];
        let profile = TasteProfile::build(&history, &[], NOW);
        assert_eq!(profile.artist_clusters(5, 5), [vec!["a", "b"], vec!["c", "d"]]);
        assert_eq!(profile.artist_clusters(1, 5), [vec!["a", "b"]]);
        assert_eq!(profile.artist_clusters(5, 1), [vec!["a"], vec!["c"], vec!["d"], vec!["b"]]);
    }

    #[test]
    fn empty_history_keeps_source_order() {
        let profile = TasteProfile::build(&[], &[], NOW);
        let ranked = profile.rerank(&track("s", "S"), vec![track("a", "A"), track("b", "B")]);
        assert_eq!(ids(&ranked), ["a", "b"]);
    }
}
