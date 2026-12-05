// Ported from OpenTune (GPL-3.0): core/src/main/java/com/opentune/data/podcasts/PodcastParser.kt. Modified for Spotibai, 2026-12-05.
//
// Podcasts as YouTube Music lays them out. A show is a browse page (`MPSP` +
// its playlist id); an episode is a video with the
// `MUSIC_VIDEO_TYPE_PODCAST_EPISODE` type, shown as a
// `musicMultiRowListItemRenderer` on show pages and shelves and as a list row
// in search.

use std::collections::HashSet;

use serde_json::Value;

use super::{PodcastEpisode, PodcastShow, PodcastShowPage};
use crate::innertube::walk::{a, collect, continuation, find, music_thumb, o, runs, s};

const SHOW_PREFIX: &str = "MPSP";
const EPISODE_TYPE: &str = "MUSIC_VIDEO_TYPE_PODCAST_EPISODE";

/// A show page: its header and the first page of episodes.
pub fn parse_show(browse_id: &str, root: &Value) -> PodcastShowPage {
    let header = find(root, "musicResponsiveHeaderRenderer");
    let title = runs(o(header, "title"));
    let description = runs(o(
        o(o(header, "description"), "musicDescriptionShelfRenderer"),
        "description",
    ));
    let show = PodcastShow {
        browse_id: browse_id.to_string(),
        title: if title.trim().is_empty() { "Podcast".into() } else { title },
        author: runs(o(header, "straplineTextOne")),
        thumbnail_url: music_thumb(header, "thumbnail"),
        description: (!description.trim().is_empty()).then_some(description),
    };
    let episodes = episodes_in(root, Some(&show));
    PodcastShowPage {
        show,
        episodes,
        continuation: continuation(root),
    }
}

/// More episodes from a show page's continuation.
pub fn parse_more_episodes(root: &Value, show: &PodcastShow) -> (Vec<PodcastEpisode>, Option<String>) {
    (episodes_in(root, Some(show)), continuation(root))
}

/// Every episode card under `root`; `show` fills in what a show page's rows leave out.
pub fn episodes_in(root: &Value, show: Option<&PodcastShow>) -> Vec<PodcastEpisode> {
    let mut seen = HashSet::new();
    collect(root, "musicMultiRowListItemRenderer")
        .into_iter()
        .filter_map(|r| multi_row(r, show))
        .filter(|e| seen.insert(e.video_id.clone()))
        .collect()
}

fn multi_row(r: &Value, show: Option<&PodcastShow>) -> Option<PodcastEpisode> {
    let r = Some(r);
    let watch = o(o(r, "onTap"), "watchEndpoint").or_else(|| {
        o(
            o(
                o(o(o(r, "overlay"), "musicItemThumbnailOverlayRenderer"), "content"),
                "musicPlayButtonRenderer",
            ),
            "playNavigationEndpoint",
        )
        .and_then(|p| o(Some(p), "watchEndpoint"))
    });
    let video_id = s(watch, "videoId")?.to_string();
    let title = runs(o(r, "title"));
    if title.trim().is_empty() {
        return None;
    }
    let show_run = a(o(r, "secondTitle"), "runs").and_then(|runs| runs.first());
    let progress = o(o(r, "playbackProgress"), "musicPlaybackProgressRenderer");
    let subtitle: Vec<&str> = a(o(r, "subtitle"), "runs")
        .map(|runs| {
            runs.iter()
                .filter_map(|x| x.get("text").and_then(Value::as_str))
                .filter(|t| t.trim() != "•")
                .collect()
        })
        .unwrap_or_default();
    let description = runs(o(r, "description"));
    let duration = runs(o(progress, "durationText"));
    let duration = duration.strip_prefix(" • ").unwrap_or(&duration).trim();
    Some(PodcastEpisode {
        video_id,
        title,
        show_title: s(show_run, "text")
            .map(str::to_string)
            .or_else(|| show.map(|s| s.title.clone()))
            .unwrap_or_default(),
        show_browse_id: s(o(o(show_run, "navigationEndpoint"), "browseEndpoint"), "browseId")
            .map(str::to_string)
            .or_else(|| show.map(|s| s.browse_id.clone())),
        thumbnail_url: music_thumb(r, "thumbnail").or_else(|| show.and_then(|s| s.thumbnail_url.clone())),
        description: (!description.trim().is_empty()).then_some(description),
        published: subtitle
            .iter()
            .rev()
            .find(|t| !t.ends_with("views"))
            .map(|t| t.trim().to_string()),
        duration_text: (!duration.is_empty()).then(|| duration.to_string()),
        played_percent: progress
            .and_then(|p| p.get("playbackProgressPercentage"))
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .clamp(0, 100) as u8,
    })
}

fn watch_of_row(r: Option<&Value>) -> Option<&Value> {
    o(
        o(
            o(o(o(r, "overlay"), "musicItemThumbnailOverlayRenderer"), "content"),
            "musicPlayButtonRenderer",
        ),
        "playNavigationEndpoint",
    )
    .and_then(|p| o(Some(p), "watchEndpoint"))
}

fn flex_runs(r: Option<&Value>) -> Vec<&Vec<Value>> {
    a(r, "flexColumns")
        .map(|cols| {
            cols.iter()
                .filter_map(|c| {
                    a(o(o(Some(c), "musicResponsiveListItemFlexColumnRenderer"), "text"), "runs")
                })
                .collect()
        })
        .unwrap_or_default()
}

fn browse_id_of(run: Option<&Value>) -> Option<&str> {
    s(o(o(run, "navigationEndpoint"), "browseEndpoint"), "browseId")
}

fn join_runs(runs: &[Value]) -> String {
    runs.iter()
        .filter_map(|r| r.get("text").and_then(Value::as_str))
        .collect()
}

/// Episode rows in a search answer (the Episodes filter).
pub fn parse_episode_search(root: &Value) -> Vec<PodcastEpisode> {
    let mut seen = HashSet::new();
    collect(root, "musicResponsiveListItemRenderer")
        .into_iter()
        .filter_map(|r| {
            let r = Some(r);
            let watch = watch_of_row(r);
            let kind = s(
                o(o(watch, "watchEndpointMusicSupportedConfigs"), "watchEndpointMusicConfig"),
                "musicVideoType",
            );
            if kind != Some(EPISODE_TYPE) {
                return None;
            }
            let video_id = s(watch, "videoId")?.to_string();
            let columns = flex_runs(r);
            let title = columns.first().map(|c| join_runs(c)).unwrap_or_default();
            if title.trim().is_empty() {
                return None;
            }
            let second: &[Value] = columns.get(1).map(|c| c.as_slice()).unwrap_or(&[]);
            let show_run = second
                .iter()
                .find(|run| browse_id_of(Some(run)).is_some_and(|id| id.starts_with(SHOW_PREFIX)));
            let show_title = s(show_run, "text").map(str::to_string);
            let published = second
                .first()
                .and_then(|x| x.get("text"))
                .and_then(Value::as_str)
                .filter(|t| show_title.as_deref() != Some(*t))
                .map(str::to_string);
            Some(PodcastEpisode {
                video_id,
                title,
                show_title: show_title.unwrap_or_default(),
                show_browse_id: browse_id_of(show_run).map(str::to_string),
                thumbnail_url: music_thumb(r, "thumbnail"),
                description: None,
                published,
                duration_text: None,
                played_percent: 0,
            })
        })
        .filter(|e| seen.insert(e.video_id.clone()))
        .collect()
}

/// Show rows in a search answer (the Podcasts filter).
pub fn parse_show_search(root: &Value) -> Vec<PodcastShow> {
    let mut seen = HashSet::new();
    collect(root, "musicResponsiveListItemRenderer")
        .into_iter()
        .filter_map(|r| {
            let r = Some(r);
            let id = browse_id_of(r).filter(|id| id.starts_with(SHOW_PREFIX))?;
            let columns = flex_runs(r);
            let title = columns.first().map(|c| join_runs(c)).unwrap_or_default();
            if title.trim().is_empty() {
                return None;
            }
            Some(PodcastShow {
                browse_id: id.to_string(),
                title,
                author: columns.get(1).map(|c| join_runs(c)).unwrap_or_default(),
                thumbnail_url: music_thumb(r, "thumbnail"),
                description: None,
            })
        })
        .filter(|show| seen.insert(show.browse_id.clone()))
        .collect()
}

/// Show cards (two-row items linking to a show page) anywhere under `root`.
pub fn shows_in(root: &Value) -> Vec<PodcastShow> {
    let mut seen = HashSet::new();
    collect(root, "musicTwoRowItemRenderer")
        .into_iter()
        .filter_map(|r| {
            let r = Some(r);
            let id = browse_id_of(r).filter(|id| id.starts_with(SHOW_PREFIX))?;
            let title = runs(o(r, "title"));
            if title.trim().is_empty() {
                return None;
            }
            Some(PodcastShow {
                browse_id: id.to_string(),
                title,
                author: runs(o(r, "subtitle")),
                thumbnail_url: music_thumb(r, "thumbnailRenderer"),
                description: None,
            })
        })
        .filter(|show| seen.insert(show.browse_id.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn thumb(url: &str) -> Value {
        json!({ "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [{ "url": "small" }, { "url": url }] } } })
    }

    fn show_page_fixture() -> Value {
        json!({
            "header": { "musicResponsiveHeaderRenderer": {
                "title": { "runs": [{ "text": "The Daily" }] },
                "straplineTextOne": { "runs": [{ "text": "The New York Times" }] },
                "thumbnail": thumb("https://img/show.jpg"),
                "description": { "musicDescriptionShelfRenderer": { "description": { "runs": [{ "text": "News, twenty minutes a day." }] } } }
            }},
            "contents": { "sectionListRenderer": { "contents": [{ "musicShelfRenderer": {
                "contents": [
                    { "musicMultiRowListItemRenderer": {
                        "title": { "runs": [{ "text": "Episode one" }] },
                        "subtitle": { "runs": [{ "text": "11h ago" }, { "text": " • " }, { "text": "5K views" }] },
                        "description": { "runs": [{ "text": "First." }] },
                        "onTap": { "watchEndpoint": { "videoId": "ep1" } },
                        "playbackProgress": { "musicPlaybackProgressRenderer": {
                            "playbackProgressPercentage": 42,
                            "durationText": { "runs": [{ "text": " • 3 hr 8 min" }] }
                        }}
                    }},
                    { "musicMultiRowListItemRenderer": {
                        "title": { "runs": [{ "text": "Episode two" }] },
                        "thumbnail": thumb("https://img/ep2.jpg"),
                        "secondTitle": { "runs": [{ "text": "Other Show", "navigationEndpoint": { "browseEndpoint": { "browseId": "MPSPother" } } }] },
                        "overlay": { "musicItemThumbnailOverlayRenderer": { "content": { "musicPlayButtonRenderer": {
                            "playNavigationEndpoint": { "watchEndpoint": { "videoId": "ep2" } } } } } }
                    }},
                    { "musicMultiRowListItemRenderer": {
                        "title": { "runs": [{ "text": "Episode one again" }] },
                        "onTap": { "watchEndpoint": { "videoId": "ep1" } }
                    }}
                ],
                "continuations": [{ "nextContinuationData": { "continuation": "NEXT" } }]
            }}]}}
        })
    }

    #[test]
    fn parses_show_page_header_and_episodes() {
        let page = parse_show("MPSPdaily", &show_page_fixture());
        assert_eq!(page.show.title, "The Daily");
        assert_eq!(page.show.author, "The New York Times");
        assert_eq!(page.show.thumbnail_url.as_deref(), Some("https://img/show.jpg"));
        assert_eq!(page.show.description.as_deref(), Some("News, twenty minutes a day."));
        assert_eq!(page.continuation.as_deref(), Some("NEXT"));
        assert_eq!(page.episodes.len(), 2);
        let first = &page.episodes[0];
        assert_eq!(first.video_id, "ep1");
        assert_eq!(first.show_title, "The Daily");
        assert_eq!(first.show_browse_id.as_deref(), Some("MPSPdaily"));
        assert_eq!(first.thumbnail_url.as_deref(), Some("https://img/show.jpg"));
        assert_eq!(first.published.as_deref(), Some("11h ago"));
        assert_eq!(first.duration_text.as_deref(), Some("3 hr 8 min"));
        assert_eq!(first.played_percent, 42);
        let second = &page.episodes[1];
        assert_eq!(second.video_id, "ep2");
        assert_eq!(second.show_title, "Other Show");
        assert_eq!(second.show_browse_id.as_deref(), Some("MPSPother"));
        assert_eq!(second.thumbnail_url.as_deref(), Some("https://img/ep2.jpg"));
    }

    #[test]
    fn untitled_show_falls_back() {
        let page = parse_show("MPSPx", &json!({}));
        assert_eq!(page.show.title, "Podcast");
        assert!(page.episodes.is_empty());
        assert!(page.continuation.is_none());
    }

    fn row(title: &str, second: Value, nav: Value, watch: Value) -> Value {
        json!({ "musicResponsiveListItemRenderer": {
            "thumbnail": thumb("https://img/row.jpg"),
            "navigationEndpoint": nav,
            "overlay": { "musicItemThumbnailOverlayRenderer": { "content": { "musicPlayButtonRenderer": { "playNavigationEndpoint": { "watchEndpoint": watch } } } } },
            "flexColumns": [
                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": title }] } } },
                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": second } } }
            ]
        }})
    }

    #[test]
    fn parses_episode_search_rows_only_for_episodes() {
        let root = json!({ "contents": [
            row("Ep A", json!([{ "text": "Aug 23, 2022" }, { "text": " • " }, { "text": "Huberman Lab", "navigationEndpoint": { "browseEndpoint": { "browseId": "MPSPhub" } } }]),
                json!(null),
                json!({ "videoId": "va", "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_PODCAST_EPISODE" } } })),
            row("A song", json!([{ "text": "Artist" }]), json!(null),
                json!({ "videoId": "vs", "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_ATV" } } }))
        ]});
        let eps = parse_episode_search(&root);
        assert_eq!(eps.len(), 1);
        assert_eq!(eps[0].video_id, "va");
        assert_eq!(eps[0].title, "Ep A");
        assert_eq!(eps[0].show_title, "Huberman Lab");
        assert_eq!(eps[0].show_browse_id.as_deref(), Some("MPSPhub"));
        assert_eq!(eps[0].published.as_deref(), Some("Aug 23, 2022"));
    }

    #[test]
    fn parses_show_search_and_cards() {
        let root = json!({ "contents": [
            row("Huberman Lab", json!([{ "text": "Podcast" }, { "text": " • " }, { "text": "Scicomm Media" }]),
                json!({ "browseEndpoint": { "browseId": "MPSPhub" } }), json!(null)),
            row("An album", json!([{ "text": "Artist" }]), json!({ "browseEndpoint": { "browseId": "MPREb_x" } }), json!(null))
        ]});
        let shows = parse_show_search(&root);
        assert_eq!(shows.len(), 1);
        assert_eq!(shows[0].browse_id, "MPSPhub");
        assert_eq!(shows[0].author, "Podcast • Scicomm Media");

        let cards = json!({ "items": [
            { "musicTwoRowItemRenderer": {
                "title": { "runs": [{ "text": "Show card" }] },
                "subtitle": { "runs": [{ "text": "Host" }] },
                "thumbnailRenderer": thumb("https://img/card.jpg"),
                "navigationEndpoint": { "browseEndpoint": { "browseId": "MPSPcard" } }
            }},
            { "musicTwoRowItemRenderer": {
                "title": { "runs": [{ "text": "Album" }] },
                "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_y" } }
            }}
        ]});
        let found = shows_in(&cards);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "Show card");
        assert_eq!(found[0].thumbnail_url.as_deref(), Some("https://img/card.jpg"));
    }
}
