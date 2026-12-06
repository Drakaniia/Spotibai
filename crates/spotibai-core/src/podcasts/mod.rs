// Ported from OpenTune (GPL-3.0): core/src/main/java/com/opentune/data/podcasts/{Podcasts,PodcastModels}.kt. Modified for Spotibai, 2026-12-05.
//
// Podcasts from YouTube Music: what's popular, shows to start with, search by
// show or episode, show pages, and topics. Shows you follow and where you
// stopped in each episode are kept in the local library
// (`library/discovery.rs`), so both work without an account. Episodes are
// YouTube videos and play by their video id like any track.

pub mod parser;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::catalog::types::{AlbumRef, ArtistRef, Track};
use crate::innertube::{InnertubeClient, InnertubeError};

const SEARCH_SHOWS: &str = "EgWKAQJQAWoKEAkQChAFEAMQBA==";
const SEARCH_EPISODES: &str = "EgWKAQJIAWoKEAkQChAFEAMQBA==";
/// How many episode positions are kept.
pub const MAX_PROGRESS: usize = 300;
/// Resume only past the first half minute, and not in the last.
pub const RESUME_MIN_MS: i64 = 30_000;
/// Subscribed shows read for "New episodes".
const LATEST_SHOWS: usize = 12;

/// Topics offered as chips, each a show search.
pub const TOPICS: [&str; 16] = [
    "News",
    "Comedy",
    "True crime",
    "Sports",
    "Business",
    "Technology",
    "Health",
    "Science",
    "History",
    "Society & culture",
    "Education",
    "Self-improvement",
    "Music",
    "TV & film",
    "Gaming",
    "Kids & family",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PodcastShow {
    pub browse_id: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PodcastEpisode {
    pub video_id: String,
    pub title: String,
    pub show_title: String,
    #[serde(default)]
    pub show_browse_id: Option<String>,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// "11h ago" or "Aug 23, 2022", as YouTube Music writes it.
    #[serde(default)]
    pub published: Option<String>,
    /// "3 hr 8 min".
    #[serde(default)]
    pub duration_text: Option<String>,
    /// How much the signed-in account has heard, 0..100.
    #[serde(default)]
    pub played_percent: u8,
}

impl PodcastEpisode {
    /// Plays like any YouTube track, credited to the show.
    pub fn to_track(&self) -> Track {
        Track {
            video_id: self.video_id.clone(),
            title: self.title.clone(),
            artists: vec![ArtistRef {
                name: self.show_title.clone(),
                id: None,
            }],
            album: Some(AlbumRef {
                name: self.show_title.clone(),
                id: None,
            }),
            duration_sec: self.duration_text.as_deref().and_then(parse_duration_text),
            explicit: false,
            thumbnail: self.thumbnail_url.clone(),
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PodcastShowPage {
    pub show: PodcastShow,
    pub episodes: Vec<PodcastEpisode>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoreEpisodes {
    pub episodes: Vec<PodcastEpisode>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicShows {
    pub topic: String,
    pub shows: Vec<PodcastShow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PodcastHome {
    pub popular: Vec<PodcastEpisode>,
    pub shows: Vec<PodcastShow>,
    pub more: Vec<TopicShows>,
}

/// Where an episode played from the podcasts pages was left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeProgress {
    pub episode: PodcastEpisode,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub updated_at: i64,
    pub finished: bool,
    /// `position / duration`, 0..1 (0 when the length is unknown).
    pub fraction: f32,
}

impl EpisodeProgress {
    pub fn new(episode: PodcastEpisode, position_ms: i64, duration_ms: i64, updated_at: i64, finished: bool) -> Self {
        let fraction = if duration_ms > 0 {
            (position_ms as f32 / duration_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            episode,
            position_ms,
            duration_ms,
            updated_at,
            finished,
            fraction,
        }
    }

    /// Where to pick it up again, or `None` to start from the top.
    pub fn resume_at(&self) -> Option<i64> {
        if self.finished || self.position_ms < RESUME_MIN_MS {
            return None;
        }
        if self.duration_ms > 0 && self.position_ms > self.duration_ms - RESUME_MIN_MS {
            return None;
        }
        Some(self.position_ms)
    }

    /// Started and not finished (shown under "Continue listening").
    pub fn in_progress(&self) -> bool {
        !self.finished && self.position_ms >= RESUME_MIN_MS
    }
}

/// Whether a position this close to the end counts as heard.
pub fn is_finished(position_ms: i64, duration_ms: i64) -> bool {
    duration_ms > 0 && position_ms >= duration_ms - RESUME_MIN_MS
}

/// "3 hr 8 min", "45 min", "1:02:03" or "12:34" in seconds.
pub fn parse_duration_text(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.contains(':') {
        let mut total: u32 = 0;
        for part in text.split(':') {
            total = total.checked_mul(60)?.checked_add(part.trim().parse().ok()?)?;
        }
        return Some(total);
    }
    let mut total = 0u32;
    let mut number: Option<u32> = None;
    for word in text.split_whitespace() {
        if let Ok(n) = word.parse::<u32>() {
            number = Some(n);
            continue;
        }
        let Some(n) = number.take() else { continue };
        let w = word.to_ascii_lowercase();
        if w.starts_with("hr") || w.starts_with("hour") || w == "h" {
            total += n * 3600;
        } else if w.starts_with("min") || w == "m" {
            total += n * 60;
        } else if w.starts_with("sec") || w == "s" {
            total += n;
        }
    }
    (total > 0).then_some(total)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// The two topics filled in up front on `day` (days since the epoch plus visits).
pub fn topic_picks(day: u64) -> Vec<&'static str> {
    let n = TOPICS.len() as u64;
    let first = (day % n) as usize;
    let second = ((day.wrapping_mul(7) + 3) % n) as usize;
    if first == second {
        vec![TOPICS[first]]
    } else {
        vec![TOPICS[first], TOPICS[second]]
    }
}

fn dedup_by<T, K: std::hash::Hash + Eq>(items: Vec<T>, key: impl Fn(&T) -> K) -> Vec<T> {
    let mut seen = std::collections::HashSet::new();
    items.into_iter().filter(|x| seen.insert(key(x))).collect()
}

#[derive(Clone)]
pub struct PodcastService {
    client: InnertubeClient,
    home_visits: Arc<AtomicU64>,
}

impl PodcastService {
    pub fn new(client: InnertubeClient) -> Self {
        Self {
            client,
            home_visits: Arc::new(AtomicU64::new(0)),
        }
    }

    /// The podcasts front page: YouTube Music's own podcasts page when it
    /// answers, and the popular episodes and suggested shows from Explore and
    /// Home otherwise, plus two topics' shows (a different pair each day).
    pub async fn home(&self) -> Result<PodcastHome, InnertubeError> {
        let day = now_ms() / 86_400_000 + self.home_visits.fetch_add(1, Ordering::Relaxed);
        let handles: Vec<_> = topic_picks(day)
            .into_iter()
            .map(|topic| {
                let svc = self.clone();
                tokio::spawn(async move {
                    let res = svc.search_shows(topic).await;
                    (topic, res)
                })
            })
            .collect();

        let (own, explore, home) = tokio::join!(
            self.client.browse("FEmusic_non_music_audio", None),
            self.client.browse("FEmusic_explore", None),
            self.client.browse("FEmusic_home", None),
        );
        let browse_ok = own.is_ok() || explore.is_ok() || home.is_ok();
        let own = own.ok();
        let mut popular = own.as_ref().map(|v| parser::episodes_in(v, None)).unwrap_or_default();
        if let Ok(explore) = &explore {
            popular.extend(parser::episodes_in(explore, None));
        }
        let popular = dedup_by(popular, |e| e.video_id.clone());
        let mut shows = own.as_ref().map(parser::shows_in).unwrap_or_default();
        if let Ok(home) = &home {
            shows.extend(parser::shows_in(home));
        }
        let shows = dedup_by(shows, |s| s.browse_id.clone());

        let mut more = Vec::new();
        let mut topic_ok = false;
        let mut first_topic_err = None;
        for h in handles {
            if let Ok((topic, res)) = h.await {
                match res {
                    Ok(topic_shows) => {
                        topic_ok = true;
                        if !topic_shows.is_empty() {
                            more.push(TopicShows {
                                topic: topic.to_string(),
                                shows: topic_shows,
                            });
                        }
                    }
                    Err(e) => {
                        if first_topic_err.is_none() {
                            first_topic_err = Some(e);
                        }
                    }
                }
            }
        }
        if !browse_ok && !topic_ok {
            return Err(first_topic_err.unwrap_or_else(|| {
                InnertubeError::Api("YouTube Music sent no podcasts".into())
            }));
        }
        Ok(PodcastHome { popular, shows, more })
    }

    pub async fn search_shows(&self, query: &str) -> Result<Vec<PodcastShow>, InnertubeError> {
        let resp = self.client.search_raw(query, Some(SEARCH_SHOWS)).await?;
        Ok(parser::parse_show_search(&resp))
    }

    pub async fn search_episodes(&self, query: &str) -> Result<Vec<PodcastEpisode>, InnertubeError> {
        let resp = self.client.search_raw(query, Some(SEARCH_EPISODES)).await?;
        Ok(parser::parse_episode_search(&resp))
    }

    pub async fn show(&self, browse_id: &str) -> Result<PodcastShowPage, InnertubeError> {
        let resp = self.client.browse(browse_id, None).await?;
        Ok(parser::parse_show(browse_id, &resp))
    }

    pub async fn more_episodes(&self, show: &PodcastShow, token: &str) -> Result<MoreEpisodes, InnertubeError> {
        let resp = self.client.browse_continuation(token).await?;
        let (episodes, continuation) = parser::parse_more_episodes(&resp, show);
        Ok(MoreEpisodes { episodes, continuation })
    }

    /// The newest few episodes of each followed show, show by show.
    pub async fn latest_from(&self, shows: &[PodcastShow], per_show: usize) -> Vec<PodcastEpisode> {
        let handles: Vec<_> = shows
            .iter()
            .take(LATEST_SHOWS)
            .map(|s| {
                let svc = self.clone();
                let id = s.browse_id.clone();
                tokio::spawn(async move {
                    svc.show(&id)
                        .await
                        .map(|page| page.episodes.into_iter().take(per_show).collect::<Vec<_>>())
                        .unwrap_or_default()
                })
            })
            .collect();
        let mut out = Vec::new();
        for h in handles {
            if let Ok(eps) = h.await {
                out.extend(eps);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ep() -> PodcastEpisode {
        PodcastEpisode {
            video_id: "v".into(),
            title: "T".into(),
            show_title: "Show".into(),
            show_browse_id: Some("MPSPx".into()),
            thumbnail_url: None,
            description: None,
            published: None,
            duration_text: Some("1 hr 2 min".into()),
            played_percent: 0,
        }
    }

    #[test]
    fn durations_parse() {
        assert_eq!(parse_duration_text("3 hr 8 min"), Some(3 * 3600 + 8 * 60));
        assert_eq!(parse_duration_text("45 min"), Some(2700));
        assert_eq!(parse_duration_text("1:02:03"), Some(3723));
        assert_eq!(parse_duration_text("soon"), None);
    }

    #[test]
    fn resume_rules_match_opentune() {
        let p = |pos, dur, fin| EpisodeProgress::new(ep(), pos, dur, 0, fin);
        assert_eq!(p(10_000, 600_000, false).resume_at(), None);
        assert_eq!(p(120_000, 600_000, false).resume_at(), Some(120_000));
        assert_eq!(p(590_000, 600_000, false).resume_at(), None);
        assert_eq!(p(120_000, 600_000, true).resume_at(), None);
        assert_eq!(p(120_000, 0, false).resume_at(), Some(120_000));
        assert!(is_finished(580_000, 600_000));
        assert!(!is_finished(100_000, 0));
        assert!((p(300_000, 600_000, false).fraction - 0.5).abs() < 1e-6);
    }

    #[test]
    fn episode_track_is_youtube_and_credited_to_show() {
        let t = ep().to_track();
        assert_eq!(t.video_id, "v");
        assert!(t.source.is_none());
        assert_eq!(t.artists[0].name, "Show");
        assert_eq!(t.duration_sec, Some(3720));
    }

    #[test]
    fn topic_picks_are_two_distinct() {
        for day in 0..40 {
            let picks = topic_picks(day);
            assert!(!picks.is_empty() && picks.len() <= 2);
        }
    }
}
