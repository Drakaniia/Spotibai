//! Daily Mixes: up to five playlists a day, each built around a group of
//! artists this user plays in the same sessions. About half the songs are ones
//! the user already knows; the rest are new picks from Deezer radio for those
//! artists, matched to YouTube Music.

use std::collections::{HashMap, HashSet};

use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};

use super::taste::{TasteProfile, artist_key, is_skip};
use super::{DAY_MS, DeezerError, DeezerTrack, RecsError, RecsService, SEARCH_CONCURRENCY, resolve};
use crate::catalog::types::{HeaderInfo, ItemKind, MusicItem, PlaylistPage, Shelf, ShelfLayout, Track};
use crate::innertube::InnertubeClient;
use crate::library::LibraryStore;
use crate::stats::{PlayRecord, main_artist};

/// Playlist ids `mix_1`..`mix_5`; `get_playlist` sends these here.
pub const MIX_PREFIX: &str = "mix_";
const MIX_COUNT: usize = 5;
const ARTISTS_PER_MIX: usize = 5;
const MIX_SIZE: usize = 50;
/// Artists per mix whose Deezer radio supplies the new songs.
const RADIO_SEEDS: usize = 3;
/// Cache keys name the day, so this only bounds how long stale days linger.
const CACHE_SECS: i64 = 2 * 24 * 3600;

/// A mix as planned on the day's first look, kept so it stays the same all day.
#[derive(Serialize, Deserialize)]
struct MixPlan {
    /// Display names, most-loved first.
    artists: Vec<String>,
    /// Known songs by these artists, best first.
    familiar: Vec<Track>,
}

impl RecsService {
    /// The "Your Daily Mixes" shelf; `None` until there is listening to group.
    pub(super) fn mixes_shelf(
        &self,
        library: &LibraryStore,
        history: &[PlayRecord],
        liked: &[Track],
        now_ms: i64,
    ) -> Result<Option<Shelf>, RecsError> {
        let plans = day_plans(library, history, liked, now_ms)?;
        let items: Vec<MusicItem> = plans
            .iter()
            .enumerate()
            .map(|(i, plan)| MusicItem {
                kind: ItemKind::Playlist,
                id: format!("{MIX_PREFIX}{}", i + 1),
                title: format!("Daily Mix {}", i + 1),
                subtitle: artist_line(&plan.artists),
                artists: Vec::new(),
                album: None,
                thumbnail: plan.familiar.first().and_then(|t| t.thumbnail.clone()),
                wide: false,
                duration_sec: None,
                explicit: false,
            })
            .collect();
        Ok((!items.is_empty()).then(|| Shelf {
            title: "Your Daily Mixes".to_owned(),
            strapline: None,
            layout: ShelfLayout::Square,
            items,
            see_all: None,
        }))
    }

    /// Today's mix for `mix_N`; `None` for an id that names no mix today.
    pub async fn daily_mix(
        &self,
        yt: &InnertubeClient,
        library: &LibraryStore,
        id: &str,
    ) -> Result<Option<PlaylistPage>, RecsError> {
        let Some(n) = id
            .strip_prefix(MIX_PREFIX)
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|n| (1..=MIX_COUNT).contains(n))
        else {
            return Ok(None);
        };
        let now_ms = chrono::Utc::now().timestamp_millis();
        let key = format!("recs:mix:{}:{n}", now_ms.div_euclid(DAY_MS));
        if let Some(hit) = library.cache_get(&key, CACHE_SECS)?
            && let Ok(page) = serde_json::from_str::<PlaylistPage>(&hit)
        {
            return Ok(Some(page));
        }

        let history = library.list_play_records()?;
        let liked = library.snapshot()?.liked_songs;
        let mut plans = day_plans(library, &history, &liked, now_ms)?;
        if n > plans.len() {
            return Ok(None);
        }
        let plan = plans.swap_remove(n - 1);
        let mut known: HashSet<String> = liked.into_iter().map(|t| t.video_id).collect();
        known.extend(history.into_iter().map(|r| r.track.video_id));
        let want = MIX_SIZE - plan.familiar.len().min(MIX_SIZE / 2);
        let fresh = self.new_songs(yt, library, &plan.artists, known, want).await;

        let tracks = interleave(&plan.familiar, &fresh);
        let page = PlaylistPage {
            id: id.to_owned(),
            header: HeaderInfo {
                title: format!("Daily Mix {n}"),
                subtitle: artist_line(&plan.artists),
                meta: format!("{} songs", tracks.len()),
                description: None,
                thumbnail: plan.familiar.first().and_then(|t| t.thumbnail.clone()),
                artists: Vec::new(),
                explicit: false,
                library: None,
            },
            tracks,
            continuation: None,
            is_local: false,
        };
        // A mix with no new songs is likely a network failure: retry on next open.
        if !fresh.is_empty()
            && let Ok(json) = serde_json::to_string(&page)
        {
            let _ = library.cache_set(&key, &json);
        }
        Ok(Some(page))
    }

    /// Up to `want` songs not in `known`, from the radios of the first seed artists.
    async fn new_songs(
        &self,
        yt: &InnertubeClient,
        library: &LibraryStore,
        artists: &[String],
        mut known: HashSet<String>,
        want: usize,
    ) -> Vec<Track> {
        let radios = futures_util::future::join_all(artists.iter().take(RADIO_SEEDS).map(|a| self.radio(a))).await;
        let lists: Vec<Vec<DeezerTrack>> = radios.into_iter().filter_map(Result::ok).collect();
        let longest = lists.iter().map(Vec::len).max().unwrap_or(0);
        let mut ids = HashSet::new();
        // Round-robin so every seed artist's radio is heard early; extra for misses and known songs.
        let candidates: Vec<DeezerTrack> = (0..longest)
            .flat_map(|i| lists.iter().filter_map(move |list| list.get(i)))
            .filter(|t| ids.insert(t.id))
            .take(want * 2)
            .cloned()
            .collect();
        stream::iter(candidates)
            .map(|track| resolve(yt, library, track))
            .buffered(SEARCH_CONCURRENCY)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .flatten()
            .map(|(_, item)| track_from_item(item))
            .filter(|t| known.insert(t.video_id.clone()))
            .take(want)
            .collect()
    }

    /// Deezer radio for the artist named `name`, the artist's own songs included.
    async fn radio(&self, name: &str) -> Result<Vec<DeezerTrack>, DeezerError> {
        match self.deezer.find_artist(name).await? {
            Some(artist) => self.deezer.artist_radio(artist.id).await,
            None => Ok(Vec::new()),
        }
    }
}

/// Today's plans, cached on first use so mixes keep their number and songs all day.
fn day_plans(
    library: &LibraryStore,
    history: &[PlayRecord],
    liked: &[Track],
    now_ms: i64,
) -> Result<Vec<MixPlan>, RecsError> {
    let key = format!("recs:mixes:{}", now_ms.div_euclid(DAY_MS));
    if let Some(hit) = library.cache_get(&key, CACHE_SECS)?
        && let Ok(plans) = serde_json::from_str::<Vec<MixPlan>>(&hit)
    {
        return Ok(plans);
    }
    let plans = plan_mixes(history, liked, now_ms);
    // Empty plans are not cached, so a new listener gets mixes the same day.
    if !plans.is_empty()
        && let Ok(json) = serde_json::to_string(&plans)
    {
        let _ = library.cache_set(&key, &json);
    }
    Ok(plans)
}

/// Groups loved artists by co-listening and ranks each group's known songs:
/// a liked song counts 3, each play that was not a skip counts 1.
fn plan_mixes(history: &[PlayRecord], liked: &[Track], now_ms: i64) -> Vec<MixPlan> {
    // YouTube songs only: radio stations, podcasts and device files make no mix.
    let history: Vec<PlayRecord> = history.iter().filter(|r| r.track.source.is_none()).cloned().collect();
    let liked: Vec<Track> = liked.iter().filter(|t| t.source.is_none()).cloned().collect();
    let profile = TasteProfile::build(&history, &liked, now_ms);

    let mut names: HashMap<String, String> = HashMap::new();
    let mut scores: HashMap<String, (f64, Track)> = HashMap::new();
    let counted = liked
        .iter()
        .map(|t| (t, 3.0))
        .chain(history.iter().filter(|r| !is_skip(r)).map(|r| (&r.track, 1.0)));
    for (track, points) in counted {
        names.entry(artist_key(track)).or_insert_with(|| main_artist(track).to_owned());
        scores
            .entry(track.video_id.clone())
            .or_insert_with(|| {
                let mut clean = track.clone();
                clean.set_video_id = None;
                clean.index = None;
                (0.0, clean)
            })
            .0 += points;
    }
    let mut by_artist: HashMap<String, Vec<(f64, Track)>> = HashMap::new();
    for (score, track) in scores.into_values().filter(|(_, t)| !profile.is_disliked(&t.video_id)) {
        by_artist.entry(artist_key(&track)).or_default().push((score, track));
    }

    profile
        .artist_clusters(MIX_COUNT, ARTISTS_PER_MIX)
        .into_iter()
        .filter_map(|group| {
            let mut songs: Vec<(f64, Track)> =
                group.iter().flat_map(|a| by_artist.remove(a).unwrap_or_default()).collect();
            songs.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.video_id.cmp(&b.1.video_id)));
            let familiar: Vec<Track> = songs.into_iter().take(MIX_SIZE).map(|(_, t)| t).collect();
            let artists = group.iter().filter_map(|a| names.get(a).cloned()).collect();
            (!familiar.is_empty()).then_some(MixPlan { artists, familiar })
        })
        .collect()
}

/// Known and new songs taking turns, half each when both have enough; the
/// other side fills any shortfall up to `MIX_SIZE`.
fn interleave(familiar: &[Track], fresh: &[Track]) -> Vec<Track> {
    let known = familiar.len().min(MIX_SIZE - fresh.len().min(MIX_SIZE / 2));
    let new = fresh.len().min(MIX_SIZE - known);
    let (mut a, mut b) = (familiar[..known].iter(), fresh[..new].iter());
    let mut out = Vec::with_capacity(known + new);
    loop {
        match (a.next(), b.next()) {
            (None, None) => return out,
            (x, y) => out.extend(x.into_iter().chain(y).cloned()),
        }
    }
}

/// "A, B, C and more", the way the card subtitle reads.
fn artist_line(artists: &[String]) -> String {
    let line = artists.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    if artists.len() > 3 { format!("{line} and more") } else { line }
}

fn track_from_item(item: MusicItem) -> Track {
    Track {
        video_id: item.id,
        title: item.title,
        artists: item.artists,
        album: item.album,
        duration_sec: item.duration_sec,
        explicit: item.explicit,
        thumbnail: item.thumbnail,
        index: None,
        plays: None,
        set_video_id: None,
        source: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::types::ArtistRef;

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

    fn tracks(prefix: &str, n: usize) -> Vec<Track> {
        (0..n).map(|i| track(&format!("{prefix}{i}"), "A")).collect()
    }

    fn play(id: &str, artist: &str, at: i64) -> PlayRecord {
        PlayRecord { id: 0, track: track(id, artist), played_at: at, listened_ms: 200_000, completed: true, context: None }
    }

    #[test]
    fn interleaves_half_and_half_and_fills_shortfalls() {
        let mix = interleave(&tracks("k", 60), &tracks("n", 60));
        assert_eq!(mix.len(), MIX_SIZE);
        assert_eq!(&mix[..3].iter().map(|t| t.video_id.as_str()).collect::<Vec<_>>(), &["k0", "n0", "k1"]);
        assert_eq!(mix.iter().filter(|t| t.video_id.starts_with('n')).count(), 25);

        let few_new = interleave(&tracks("k", 60), &tracks("n", 5));
        assert_eq!((few_new.len(), few_new.iter().filter(|t| t.video_id.starts_with('n')).count()), (50, 5));
        let few_known = interleave(&tracks("k", 3), &tracks("n", 60));
        assert_eq!((few_known.len(), few_known.iter().filter(|t| t.video_id.starts_with('k')).count()), (50, 3));
        assert!(interleave(&[], &[]).is_empty());
    }

    #[test]
    fn plans_one_mix_per_colistened_group_with_display_names() {
        let day = 10 * DAY_MS;
        let history = vec![
            play("a1", "Adele", day),
            play("a1", "Adele", day + 60_000),
            play("b1", "Björk", day + 120_000),
            play("c1", "Cher", day + DAY_MS),
        ];
        let liked = vec![track("b2", "Björk")];
        let plans = plan_mixes(&history, &liked, 100 * DAY_MS);
        let summary: Vec<(Vec<&str>, Vec<&str>)> = plans
            .iter()
            .map(|p| {
                (p.artists.iter().map(String::as_str).collect(), p.familiar.iter().map(|t| t.video_id.as_str()).collect())
            })
            .collect();
        // Björk's liked song (3) outranks Adele's two plays (2).
        assert_eq!(summary, [(vec!["Björk", "Adele"], vec!["b2", "a1", "b1"]), (vec!["Cher"], vec!["c1"])]);
    }

    #[test]
    fn card_subtitle_names_three_artists() {
        let names = |n: usize| (0..n).map(|i| format!("A{i}")).collect::<Vec<_>>();
        assert_eq!(artist_line(&names(2)), "A0, A1");
        assert_eq!(artist_line(&names(5)), "A0, A1, A2 and more");
    }
}
