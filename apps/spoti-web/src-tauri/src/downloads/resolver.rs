use serde_json::Value;
use spotibai_core::catalog::types::{AlbumRef, ArtistRef, ItemKind, Track};
use spotibai_core::innertube::parser;
use spotibai_core::recs::matching::best_match_with_duration;

use super::helpers::{
    is_playlist_mosaic_url, is_valid_video_id, join_artists, parse_spotify_link,
    parse_spotify_next_data, parse_spotify_track_id, parse_youtube_link, YoutubeTarget,
};
use super::types::{PreviewTrack, ResolvedPreview, SpotifyTrackQuery};
use super::{DownloadService, MAX_PLAYLIST_PAGES};

impl DownloadService {
    pub(super) async fn fetch_spotify_track_thumbnail(&self, track_id: &str) -> Option<String> {
        let oembed_url = format!(
            "https://open.spotify.com/oembed?url=https://open.spotify.com/track/{track_id}"
        );
        let resp: Value = self
            .inner
            .web_http
            .get(&oembed_url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        resp.get("thumbnail_url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && !is_playlist_mosaic_url(s))
            .map(ToOwned::to_owned)
    }

    pub(super) async fn match_spotify_track(&self, query: &SpotifyTrackQuery) -> Result<Track, String> {
        let search_text = format!("{} {}", query.title.trim(), query.artist.trim());
        let candidates = self
            .inner
            .innertube
            .spotify_import_song_search(&search_text)
            .await
            .map_err(|e| e.to_string())?;
        let album = query.album.as_deref().unwrap_or("");
        let picked = best_match_with_duration(
            &query.title,
            &query.artist,
            album,
            query.duration_sec,
            candidates.clone(),
        )
        .or_else(|| candidates.into_iter().find(|item| item.kind == ItemKind::Song && is_valid_video_id(&item.id)));

        let item = picked.ok_or_else(|| format!("No match found for {} — {}", query.title, query.artist))?;
        let mut thumbnail = query
            .thumbnail
            .clone()
            .filter(|u| !u.trim().is_empty() && !is_playlist_mosaic_url(u));
        if thumbnail.is_none() {
            if let Some(track_id) = query.key.as_deref().and_then(parse_spotify_track_id) {
                thumbnail = self.fetch_spotify_track_thumbnail(&track_id).await;
            }
        }
        let thumbnail = thumbnail.or(item.thumbnail);

        Ok(Track {
            video_id: item.id,
            title: if query.title.trim().is_empty() { item.title } else { query.title.clone() },
            artists: if query.artist.trim().is_empty() {
                item.artists
            } else {
                vec![ArtistRef {
                    name: query.artist.clone(),
                    id: None,
                }]
            },
            album: query
                .album
                .clone()
                .filter(|s| !s.is_empty())
                .map(|name| AlbumRef { name, id: None })
                .or(item.album),
            duration_sec: query.duration_sec.or(item.duration_sec),
            explicit: item.explicit,
            thumbnail,
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        })
    }

    pub(super) async fn resolve_input_url(&self, raw: &str) -> Result<ResolvedPreview, String> {
        if raw.is_empty() {
            return Err("Enter a Spotify or YouTube Music link".into());
        }

        if let Some((kind, id)) = parse_spotify_link(raw) {
            return self.resolve_spotify_embed(&kind, &id).await;
        }

        if let Some(target) = parse_youtube_link(raw) {
            return match target {
                YoutubeTarget::Playlist(id) => self.resolve_yt_playlist(&id).await,
                YoutubeTarget::Album(id) => self.resolve_yt_album(&id).await,
                YoutubeTarget::Video(id) => self.resolve_yt_video(&id).await,
            };
        }

        Err("Paste a valid Spotify (track/album/playlist) or YouTube Music link".into())
    }

    pub(super) async fn resolve_spotify_embed(
        &self,
        kind: &str,
        id: &str,
    ) -> Result<ResolvedPreview, String> {
        let embed_url = format!("https://open.spotify.com/embed/{kind}/{id}");
        let html = self
            .inner
            .web_http
            .get(&embed_url)
            .send()
            .await
            .map_err(|e| format!("Failed to reach Spotify: {e}"))?
            .error_for_status()
            .map_err(|e| format!("Spotify returned {e}"))?
            .text()
            .await
            .map_err(|e| format!("Failed to read Spotify page: {e}"))?;

        if let Some(preview) = parse_spotify_next_data(kind, id, &html) {
            return Ok(preview);
        }

        // Fallback to oEmbed for single-track metadata if embed JSON structure changed.
        if kind == "track" {
            let oembed_url = format!(
                "https://open.spotify.com/oembed?url=https://open.spotify.com/track/{id}"
            );
            let resp: Value = self
                .inner
                .web_http
                .get(&oembed_url)
                .send()
                .await
                .map_err(|e| format!("Spotify oEmbed error: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Invalid Spotify oEmbed response: {e}"))?;
            let title = resp.get("title").and_then(Value::as_str).unwrap_or("Track").to_string();
            let thumbnail = resp
                .get("thumbnail_url")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            return Ok(ResolvedPreview {
                kind: "track".into(),
                id: id.into(),
                title: title.clone(),
                subtitle: "Spotify Track".into(),
                thumbnail: thumbnail.clone(),
                source: "spotify",
                tracks: vec![PreviewTrack {
                    key: format!("sp:{id}"),
                    title,
                    artist: String::new(),
                    album: None,
                    duration_sec: None,
                    thumbnail,
                    track: None,
                    source: "spotify",
                }],
            });
        }

        Err("Could not read track metadata from this Spotify link".into())
    }

    pub(super) async fn resolve_yt_album(&self, id: &str) -> Result<ResolvedPreview, String> {
        let resp = self
            .inner
            .innertube
            .browse(id, None)
            .await
            .map_err(|e| e.to_string())?;
        let album = parser::parse_album(id, &resp);
        let fallback_thumb = album.header.thumbnail.clone();
        let tracks = album
            .tracks
            .into_iter()
            .filter(|t| is_valid_video_id(&t.video_id))
            .map(|mut t| {
                if t.thumbnail.is_none() {
                    t.thumbnail = fallback_thumb.clone();
                }
                let artist = join_artists(&t);
                PreviewTrack {
                    key: t.video_id.clone(),
                    title: t.title.clone(),
                    artist,
                    album: t.album.as_ref().map(|a| a.name.clone()),
                    duration_sec: t.duration_sec,
                    thumbnail: t.thumbnail.clone(),
                    track: Some(t),
                    source: "youtube",
                }
            })
            .collect();
        Ok(ResolvedPreview {
            kind: "album".into(),
            id: album.id,
            title: album.header.title,
            subtitle: album.header.subtitle,
            thumbnail: fallback_thumb,
            source: "youtube",
            tracks,
        })
    }

    pub(super) async fn resolve_yt_playlist(&self, raw_id: &str) -> Result<ResolvedPreview, String> {
        let browse_id = if raw_id.starts_with("VL") {
            raw_id.to_string()
        } else {
            format!("VL{raw_id}")
        };
        let resp = self
            .inner
            .innertube
            .browse(&browse_id, None)
            .await
            .map_err(|e| e.to_string())?;
        let mut page = parser::parse_playlist(raw_id, &resp);
        let mut next = page.continuation.take();
        let mut pages = 0usize;
        while let Some(token) = next {
            if pages >= MAX_PLAYLIST_PAGES {
                break;
            }
            pages += 1;
            let Ok(more_resp) = self.inner.innertube.browse_continuation(&token).await else {
                break;
            };
            let (more_tracks, following) = parser::parse_playlist_tracks_page(&more_resp);
            page.tracks.extend(more_tracks);
            next = following;
        }
        let fallback_thumb = page.header.thumbnail.clone();
        let tracks = page
            .tracks
            .into_iter()
            .filter(|t| is_valid_video_id(&t.video_id))
            .map(|t| {
                let artist = join_artists(&t);
                PreviewTrack {
                    key: t.video_id.clone(),
                    title: t.title.clone(),
                    artist,
                    album: t.album.as_ref().map(|a| a.name.clone()),
                    duration_sec: t.duration_sec,
                    thumbnail: t.thumbnail.clone().or_else(|| fallback_thumb.clone()),
                    track: Some(t),
                    source: "youtube",
                }
            })
            .collect();
        Ok(ResolvedPreview {
            kind: "playlist".into(),
            id: page.id,
            title: page.header.title,
            subtitle: page.header.subtitle,
            thumbnail: fallback_thumb,
            source: "youtube",
            tracks,
        })
    }

    pub(super) async fn resolve_yt_video(&self, video_id: &str) -> Result<ResolvedPreview, String> {
        let next_resp = self
            .inner
            .innertube
            .next(video_id)
            .await
            .map_err(|e| e.to_string())?;
        let queue = parser::parse_watch_queue(&next_resp);
        let track = queue
            .into_iter()
            .find(|t| t.video_id == video_id)
            .unwrap_or_else(|| Track {
                video_id: video_id.to_string(),
                title: video_id.to_string(),
                artists: vec![],
                album: None,
                duration_sec: None,
                explicit: false,
                thumbnail: Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")),
                index: None,
                plays: None,
                set_video_id: None,
                source: None,
            });
        let artist = join_artists(&track);
        let title = track.title.clone();
        let thumb = track.thumbnail.clone();
        Ok(ResolvedPreview {
            kind: "track".into(),
            id: video_id.into(),
            title: title.clone(),
            subtitle: artist.clone(),
            thumbnail: thumb.clone(),
            source: "youtube",
            tracks: vec![PreviewTrack {
                key: video_id.into(),
                title,
                artist,
                album: track.album.as_ref().map(|a| a.name.clone()),
                duration_sec: track.duration_sec,
                thumbnail: thumb,
                track: Some(track),
                source: "youtube",
            }],
        })
    }
}

