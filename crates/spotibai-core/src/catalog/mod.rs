// Modified 2026-12-05 for Spotibai.

pub mod home_shelves;
pub mod mappers;
pub mod menu;
pub mod types;

use std::collections::HashSet;

use crate::innertube::parser;
use crate::innertube::{InnertubeClient, InnertubeError};
use crate::library::{LibrarySnapshot, SavedItem};

use types::{
    AccountProfile, AlbumPage, ArtistPage, BrowseLink, BrowsePage, ExplorePage, ForYouPage,
    HeaderInfo, HomePage, MusicItem, PlaylistPage, SearchResults, Shelf, ShelfLayout, Suggestions,
    Track,
};

const ARTIST_TOP_SONGS: usize = 20;
const REMOTE_LIBRARY_MAX_PAGES: usize = 5;
const SEARCH_FEATURED_PLAYLISTS: &str = "EgeKAQQoADgBagwQBBAFEBUQEBAKEBE%3D";
const SEARCH_COMMUNITY_PLAYLISTS: &str = "EgeKAQQoAEABagwQBBAFEBUQEBAKEBE%3D";
const SEARCH_PLAYLIST_LIMIT: usize = 30;

#[derive(Clone)]
pub struct CatalogService {
    client: InnertubeClient,
}

impl CatalogService {
    pub fn new(client: InnertubeClient) -> Self {
        Self { client }
    }

    pub fn client(&self) -> &InnertubeClient {
        &self.client
    }

    pub async fn home(&self) -> Result<HomePage, InnertubeError> {
        self.home_with_params(None).await
    }

    pub async fn home_with_params(&self, params: Option<&str>) -> Result<HomePage, InnertubeError> {
        let resp = self.client.browse("FEmusic_home", params).await?;
        Ok(parser::parse_home(&resp))
    }

    pub async fn home_continuation(&self, token: &str) -> Result<HomePage, InnertubeError> {
        let resp = self.client.browse_continuation(token).await?;
        Ok(parser::parse_home(&resp))
    }

    /// Personalized YouTube Music feed: Recap / Listening Overview, Mixed for You
    /// (My Supermix, My Mixes, Mood Mixes), Home Mood Chips + Speed Dial, and Listening History.
    pub async fn for_you(&self, home_params: Option<&str>) -> Result<ForYouPage, InnertubeError> {
        if !self.client.is_signed_in().await {
            return Ok(ForYouPage {
                signed_in: false,
                chips: Vec::new(),
                recap_shelves: Vec::new(),
                mixed_shelves: Vec::new(),
                home_shelves: Vec::new(),
                history_shelves: Vec::new(),
                continuation: None,
            });
        }

        let (home_res, recap_res, mixed_res, history_res) = tokio::join!(
            self.client.browse("FEmusic_home", home_params),
            self.client.browse("FEmusic_listening_overview", None),
            self.client.browse("FEmusic_mixed_for_you", None),
            self.client.browse("FEmusic_history", Some("oggECgIIAQ%3D%3D")),
        );

        let all_failed =
            home_res.is_err() && recap_res.is_err() && mixed_res.is_err() && history_res.is_err();
        if all_failed {
            return Err(home_res.unwrap_err());
        }

        let home_page = home_res.map(|r| parser::parse_home(&r)).unwrap_or(HomePage {
            chips: Vec::new(),
            shelves: Vec::new(),
            continuation: None,
        });
        let recap_shelves = recap_res
            .map(|r| parser::parse_listening_overview(&r))
            .unwrap_or_default();
        let mixed_shelves = mixed_res
            .map(|r| parser::parse_mixed_for_you(&r))
            .unwrap_or_default();
        let history_shelves = history_res
            .map(|r| parser::parse_history(&r))
            .unwrap_or_default();

        Ok(ForYouPage {
            signed_in: true,
            chips: home_page.chips,
            recap_shelves,
            mixed_shelves,
            home_shelves: home_page.shelves,
            history_shelves,
            continuation: home_page.continuation,
        })
    }

    pub async fn explore(&self) -> Result<ExplorePage, InnertubeError> {
        let (explore_res, moods_res) = tokio::join!(
            self.client.browse("FEmusic_explore", None),
            self.client.browse("FEmusic_moods_and_genres", None),
        );
        let shelves = match explore_res {
            Ok(resp) => parser::parse_home(&resp).shelves,
            Err(e) => {
                if moods_res.is_err() {
                    return Err(e);
                }
                Vec::new()
            }
        };
        let categories = match moods_res {
            Ok(resp) => parser::parse_mood_and_genres(&resp),
            Err(_) => Vec::new(),
        };
        Ok(ExplorePage {
            shelves,
            categories,
        })
    }

    /// YouTube Music's charts for an ISO country code ("ZZ" = global): chart playlists
    /// (Top 100, Daily Top, Trending 20) and top artists.
    pub async fn charts(&self, country: &str) -> Result<Vec<Shelf>, InnertubeError> {
        let mut resp = self.client.charts(Some(country)).await?;
        // The parser drops shelves titled "video"; these are playlists, so retitle before parsing.
        if let Some(sections) = resp
            .pointer_mut("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
            .and_then(serde_json::Value::as_array_mut)
        {
            for section in sections {
                if let Some(text) = section.pointer_mut(
                    "/musicCarouselShelfRenderer/header/musicCarouselShelfBasicHeaderRenderer/title/runs/0/text",
                ) && text.as_str() == Some("Video charts")
                {
                    *text = "Trending charts".into();
                }
            }
        }
        Ok(parser::parse_home(&resp).shelves)
    }

    /// Popular and viral YouTube Music playlists for a region ("ZZ" = worldwide).
    pub async fn popular_playlists(
        &self,
        country: &str,
        country_name: &str,
    ) -> Result<Option<Shelf>, InnertubeError> {
        let (featured_query, community_query, title) =
            popular_playlists_query_and_title(country, country_name);
        let (featured_res, community_res) = tokio::join!(
            self.client
                .search_raw(&featured_query, Some(SEARCH_FEATURED_PLAYLISTS)),
            self.client
                .search_raw(&community_query, Some(SEARCH_COMMUNITY_PLAYLISTS)),
        );
        let featured = featured_res
            .as_ref()
            .ok()
            .map(|r| parser::parse_search_for_query(r, &featured_query).playlists)
            .unwrap_or_default();
        let community = community_res
            .as_ref()
            .ok()
            .map(|r| parser::parse_search_for_query(r, &community_query).playlists)
            .unwrap_or_default();
        if featured.is_empty() && community.is_empty() {
            if let Err(e) = featured_res {
                return Err(e);
            }
            if let Err(e) = community_res {
                return Err(e);
            }
            return Ok(None);
        }
        let items = merge_search_playlists(featured, Vec::new(), community);
        Ok(Some(Shelf {
            title,
            strapline: Some("Popular on YouTube Music".to_string()),
            layout: ShelfLayout::Square,
            items,
            see_all: Some(BrowseLink {
                browse_id: "SPOTIBAI_POPULAR_PLAYLISTS".to_string(),
                params: Some(country.to_string()),
            }),
        }))
    }

    /// New albums and singles.
    pub async fn new_releases(&self) -> Result<Vec<Shelf>, InnertubeError> {
        let resp = self.client.browse("FEmusic_new_releases_albums", None).await?;
        Ok(parser::parse_home(&resp).shelves)
    }

    pub async fn browse(
        &self,
        browse_id: &str,
        params: Option<&str>,
        fallback_title: &str,
    ) -> Result<BrowsePage, InnertubeError> {
        let resp = self.client.browse(browse_id, params).await?;
        Ok(parser::parse_browse(fallback_title, &resp))
    }

    pub async fn search(&self, query: &str) -> Result<SearchResults, InnertubeError> {
        let (main_res, featured_res, community_res) = tokio::join!(
            self.client.search_raw(query, None),
            self.client.search_raw(query, Some(SEARCH_FEATURED_PLAYLISTS)),
            self.client.search_raw(query, Some(SEARCH_COMMUNITY_PLAYLISTS)),
        );
        let main_resp = main_res?;
        let mut results = parser::parse_search_for_query(&main_resp, query);
        let featured = featured_res
            .ok()
            .map(|r| parser::parse_search_for_query(&r, query).playlists)
            .unwrap_or_default();
        let community = community_res
            .ok()
            .map(|r| parser::parse_search_for_query(&r, query).playlists)
            .unwrap_or_default();
        results.playlists = merge_search_playlists(featured, results.playlists, community);
        Ok(results)
    }

    pub async fn suggestions(&self, input: &str) -> Result<Suggestions, InnertubeError> {
        if input.trim().is_empty() {
            return Ok(Suggestions {
                queries: Vec::new(),
                items: Vec::new(),
            });
        }
        let resp = self.client.search_suggestions_raw(input).await?;
        Ok(parser::parse_search_suggestions(&resp))
    }

    pub async fn album(&self, id: &str) -> Result<AlbumPage, InnertubeError> {
        let resp = self.client.browse(id, None).await?;
        Ok(parser::parse_album(id, &resp))
    }

    pub async fn artist(&self, id: &str) -> Result<ArtistPage, InnertubeError> {
        let resp = self.client.browse(id, None).await?;
        let mut page = parser::parse_artist(id, &resp);
        if page.top_songs.len() < ARTIST_TOP_SONGS {
            if let Some(ref link) = page.top_songs_see_all {
                if link.browse_id.starts_with("VL") {
                    if let Ok(playlist) = self.playlist(&link.browse_id).await {
                        if playlist.tracks.len() > page.top_songs.len() {
                            page.top_songs = playlist
                                .tracks
                                .into_iter()
                                .take(ARTIST_TOP_SONGS)
                                .collect();
                        }
                    }
                }
            }
        }
        Ok(page)
    }

    pub async fn playlist(&self, id: &str) -> Result<PlaylistPage, InnertubeError> {
        let browse_id = if id.starts_with("PL") || id.starts_with("OLAK") || id.starts_with("RD") {
            format!("VL{id}")
        } else {
            id.to_string()
        };
        match self.client.browse(&browse_id, None).await {
            Ok(resp) => {
                let mut page = parser::parse_playlist(id, &resp);
                if page.tracks.is_empty() && id.starts_with("RD") {
                    return self.mix_playlist(id).await;
                }
                page.continuation = self
                    .append_playlist_pages(&mut page.tracks, page.continuation.take())
                    .await;
                Ok(page)
            }
            Err(e) if id.starts_with("RD") || id.starts_with("VLRD") => {
                self.mix_playlist(id.trim_start_matches("VL")).await.or(Err(e))
            }
            Err(e) => Err(e),
        }
    }

    async fn mix_playlist(&self, playlist_id: &str) -> Result<PlaylistPage, InnertubeError> {
        let resp = self.client.mix_queue(playlist_id).await?;
        let tracks = parser::parse_watch_queue(&resp);
        let thumb = tracks.first().and_then(|t| t.thumbnail.clone());
        Ok(PlaylistPage {
            id: playlist_id.to_string(),
            header: HeaderInfo {
                title: "Mix".into(),
                subtitle: "Playlist".into(),
                meta: format!("{} songs", tracks.len()),
                description: None,
                thumbnail: thumb,
                artists: Vec::new(),
                explicit: false,
                library: None,
            },
            tracks,
            continuation: None,
            is_local: false,
        })
    }

    pub async fn account_profile(&self) -> Result<Option<AccountProfile>, InnertubeError> {
        let resp = self.client.account_menu().await?;
        Ok(parser::parse_account(&resp))
    }

    pub async fn remote_library(&self) -> Result<LibrarySnapshot, InnertubeError> {
        if !self.client.is_signed_in().await {
            return Err(InnertubeError::NotSignedIn);
        }
        let (liked_res, playlists_res, albums_res, artists_res) = tokio::join!(
            self.remote_liked_songs(),
            self.remote_library_playlists(),
            self.remote_library_category("FEmusic_liked_albums", "album"),
            self.remote_library_artists(),
        );

        let any_signed_out = matches!(liked_res, Err(InnertubeError::NotSignedIn))
            || matches!(playlists_res, Err(InnertubeError::NotSignedIn))
            || matches!(albums_res, Err(InnertubeError::NotSignedIn))
            || matches!(artists_res, Err(InnertubeError::NotSignedIn));

        if liked_res.is_err() && playlists_res.is_err() && albums_res.is_err() && artists_res.is_err() {
            if any_signed_out {
                return Err(InnertubeError::NotSignedIn);
            }
            return Err(liked_res.unwrap_err());
        }

        let liked_songs = liked_res.unwrap_or_default();
        let saved_playlists = playlists_res.unwrap_or_default();
        let saved_albums = albums_res.unwrap_or_default();
        let saved_artists = artists_res.unwrap_or_default();

        if any_signed_out
            && liked_songs.is_empty()
            && saved_playlists.is_empty()
            && saved_albums.is_empty()
            && saved_artists.is_empty()
        {
            return Err(InnertubeError::NotSignedIn);
        }

        Ok(LibrarySnapshot {
            is_remote: true,
            liked_songs,
            saved_albums,
            saved_artists,
            saved_playlists,
            local_playlists: Vec::new(),
        })
    }

    async fn append_playlist_pages(
        &self,
        tracks: &mut Vec<Track>,
        mut token: Option<String>,
    ) -> Option<String> {
        let mut seen: HashSet<String> = tracks.iter().map(|t| t.video_id.clone()).collect();
        let mut pages = 0usize;
        while let Some(tok) = token {
            if pages >= REMOTE_LIBRARY_MAX_PAGES {
                return Some(tok);
            }
            pages += 1;
            let Ok(next_resp) = self.client.browse_continuation(&tok).await else {
                return None;
            };
            let (next_tracks, next_tok) = parser::parse_playlist_tracks_page(&next_resp);
            let before = tracks.len();
            for t in next_tracks {
                if seen.insert(t.video_id.clone()) {
                    tracks.push(t);
                }
            }
            if tracks.len() == before || next_tok.as_deref() == Some(tok.as_str()) {
                return None;
            }
            token = next_tok;
        }
        None
    }

    async fn remote_liked_songs(&self) -> Result<Vec<Track>, InnertubeError> {
        let first_resp = match self.client.browse("VLLM", None).await {
            Ok(r) => r,
            Err(_) => self.client.browse("FEmusic_liked_videos", None).await?,
        };
        let (mut tracks, token) = parser::parse_playlist_tracks_page(&first_resp);
        if tracks.is_empty() && parser::answered_signed_out(&first_resp) {
            return Err(InnertubeError::NotSignedIn);
        }
        let _ = self.append_playlist_pages(&mut tracks, token).await;
        Ok(tracks)
    }

    async fn remote_library_playlists(&self) -> Result<Vec<SavedItem>, InnertubeError> {
        let first_resp = self.client.browse("FEmusic_liked_playlists", None).await?;
        let (first_items, mut token) = parser::parse_library_item_page(&first_resp);
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        for item in first_items {
            if is_liked_music_id(&item.id) {
                continue;
            }
            if seen.insert(item.id.clone()) {
                items.push(item);
            }
        }
        let mut pages = 0usize;
        while let Some(tok) = token {
            if pages >= REMOTE_LIBRARY_MAX_PAGES {
                break;
            }
            pages += 1;
            let Ok(next_resp) = self.client.browse_continuation(&tok).await else {
                break;
            };
            let (next_items, next_tok) = parser::parse_library_item_page(&next_resp);
            let before = items.len();
            for item in next_items {
                if is_liked_music_id(&item.id) {
                    continue;
                }
                if seen.insert(item.id.clone()) {
                    items.push(item);
                }
            }
            if items.len() == before || next_tok.as_deref() == Some(tok.as_str()) {
                break;
            }
            token = next_tok;
        }

        if items.is_empty() {
            items = parser::loose_library_playlists(&first_resp)
                .into_iter()
                .filter(|i| !is_liked_music_id(&i.id))
                .collect();
            if items.is_empty() {
                if let Ok(landing) = self.client.browse("FEmusic_library_landing", None).await {
                    let (landing_items, _) = parser::parse_library_item_page(&landing);
                    items = landing_items
                        .into_iter()
                        .filter(|i| i.id.starts_with("VL") && !is_liked_music_id(&i.id))
                        .collect();
                    if items.is_empty() {
                        items = parser::loose_library_playlists(&landing)
                            .into_iter()
                            .filter(|i| !is_liked_music_id(&i.id))
                            .collect();
                    }
                }
            }
            if items.is_empty() && parser::answered_signed_out(&first_resp) {
                return Err(InnertubeError::NotSignedIn);
            }
        }

        Ok(items
            .into_iter()
            .map(|i| music_item_to_saved("playlist", i))
            .collect())
    }

    async fn remote_library_category(
        &self,
        browse_id: &str,
        kind: &str,
    ) -> Result<Vec<SavedItem>, InnertubeError> {
        let first_resp = self.client.browse(browse_id, None).await?;
        let (first_items, mut token) = parser::parse_library_item_page(&first_resp);
        if first_items.is_empty() && parser::answered_signed_out(&first_resp) {
            return Err(InnertubeError::NotSignedIn);
        }
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        for item in first_items {
            if seen.insert(item.id.clone()) {
                items.push(item);
            }
        }
        let mut pages = 0usize;
        while let Some(tok) = token {
            if pages >= REMOTE_LIBRARY_MAX_PAGES {
                break;
            }
            pages += 1;
            let Ok(next_resp) = self.client.browse_continuation(&tok).await else {
                break;
            };
            let (next_items, next_tok) = parser::parse_library_item_page(&next_resp);
            let before = items.len();
            for item in next_items {
                if seen.insert(item.id.clone()) {
                    items.push(item);
                }
            }
            if items.len() == before || next_tok.as_deref() == Some(tok.as_str()) {
                break;
            }
            token = next_tok;
        }
        Ok(items
            .into_iter()
            .map(|i| music_item_to_saved(kind, i))
            .collect())
    }

    async fn remote_library_artists(&self) -> Result<Vec<SavedItem>, InnertubeError> {
        let primary = self
            .remote_library_category("FEmusic_library_corpus_track_artists", "artist")
            .await;
        match primary {
            Ok(list) if !list.is_empty() => Ok(list),
            Ok(_) => {
                self.remote_library_category("FEmusic_library_corpus_artists", "artist")
                    .await
            }
            Err(InnertubeError::NotSignedIn) => Err(InnertubeError::NotSignedIn),
            Err(e) => self
                .remote_library_category("FEmusic_library_corpus_artists", "artist")
                .await
                .or(Err(e)),
        }
    }

    pub async fn rate_video(&self, video_id: &str, liked: bool) -> Result<(), InnertubeError> {
        self.client.rate_video(video_id, liked).await
    }

    pub async fn rate_playlist(&self, playlist_id: &str, saved: bool) -> Result<(), InnertubeError> {
        self.client.rate_playlist(playlist_id, saved).await
    }

    pub async fn set_subscribed(&self, channel_id: &str, subscribed: bool) -> Result<(), InnertubeError> {
        self.client.set_subscribed(channel_id, subscribed).await
    }

    pub async fn create_remote_playlist(
        &self,
        title: &str,
        description: Option<&str>,
    ) -> Result<String, InnertubeError> {
        self.client.create_playlist(title, description).await
    }

    pub async fn rename_remote_playlist(
        &self,
        playlist_id: &str,
        title: &str,
    ) -> Result<(), InnertubeError> {
        self.client.rename_playlist(playlist_id, title).await
    }

    pub async fn delete_remote_playlist(&self, playlist_id: &str) -> Result<(), InnertubeError> {
        self.client.delete_playlist(playlist_id).await
    }

    pub async fn add_to_remote_playlist(
        &self,
        playlist_id: &str,
        video_id: &str,
    ) -> Result<Option<String>, InnertubeError> {
        self.client.add_to_playlist(playlist_id, video_id).await
    }

    pub async fn remove_from_remote_playlist(
        &self,
        playlist_id: &str,
        set_video_id: &str,
        video_id: &str,
    ) -> Result<(), InnertubeError> {
        self.client
            .remove_from_playlist(playlist_id, set_video_id, video_id)
            .await
    }
}

fn is_liked_music_id(id: &str) -> bool {
    matches!(id, "VLLM" | "LM")
}

fn popular_playlists_query_and_title(country: &str, country_name: &str) -> (String, String, String) {
    if country.eq_ignore_ascii_case("ZZ") || country_name.trim().eq_ignore_ascii_case("the world") {
        (
            "top hits worldwide".to_string(),
            "viral hits".to_string(),
            "Popular playlists worldwide".to_string(),
        )
    } else {
        let name = country_name.trim();
        (
            format!("top hits {name}"),
            format!("viral hits {name}"),
            format!("Popular playlists in {name}"),
        )
    }
}

fn parse_playlist_views(subtitle: &str) -> u64 {
    let lower = subtitle.to_ascii_lowercase();
    for segment in lower.split(|c: char| c == '·' || c == '|' || c == '•') {
        let trimmed = segment.trim();
        let has_metric = trimmed.contains("view")
            || trimmed.contains("play")
            || trimmed.contains("listen")
            || trimmed.contains("save");
        if !has_metric {
            continue;
        }
        let token = trimmed.split_whitespace().next().unwrap_or("");
        let clean = token.replace(',', "");
        let (num_str, mult) = if let Some(n) = clean.strip_suffix('b') {
            (n, 1_000_000_000.0)
        } else if let Some(n) = clean.strip_suffix('m') {
            (n, 1_000_000.0)
        } else if let Some(n) = clean.strip_suffix('k') {
            (n, 1_000.0)
        } else {
            (clean.as_str(), 1.0)
        };
        if let Ok(val) = num_str.parse::<f64>() {
            if val.is_finite() && val >= 0.0 {
                return (val * mult) as u64;
            }
        }
    }
    0
}

fn merge_search_playlists(
    featured: Vec<MusicItem>,
    main: Vec<MusicItem>,
    community: Vec<MusicItem>,
) -> Vec<MusicItem> {
    let mut seen = HashSet::new();
    let mut merged: Vec<(usize, u64, MusicItem)> = Vec::new();
    for (idx, item) in featured
        .into_iter()
        .chain(main)
        .chain(community)
        .enumerate()
    {
        if seen.insert(item.id.clone()) {
            let views = parse_playlist_views(&item.subtitle);
            merged.push((idx, views, item));
        }
    }
    // Stable-feeling rank: higher known view/play count first, otherwise keep featured -> main -> community order.
    merged.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    merged
        .into_iter()
        .take(SEARCH_PLAYLIST_LIMIT)
        .map(|(_, _, item)| item)
        .collect()
}

fn music_item_to_saved(kind: &str, item: MusicItem) -> SavedItem {
    let playlist_id = (kind == "playlist")
        .then(|| item.id.strip_prefix("VL").unwrap_or(&item.id).to_string());
    SavedItem {
        kind: kind.to_string(),
        id: item.id,
        title: item.title,
        subtitle: item.subtitle,
        thumbnail: item.thumbnail,
        playlist_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "live network check for M2 catalog"]
    async fn live_catalog_endpoints() {
        let catalog = CatalogService::new(InnertubeClient::new());

        let home = catalog.home().await.unwrap();
        println!("home shelves = {}", home.shelves.len());
        assert!(!home.shelves.is_empty());

        let explore = catalog.explore().await.unwrap();
        println!(
            "explore shelves = {}, category groups = {}",
            explore.shelves.len(),
            explore.categories.len()
        );
        assert!(!explore.shelves.is_empty() || !explore.categories.is_empty());

        let search = catalog.search("Daft Punk Discovery").await.unwrap();
        println!(
            "search top={} songs={} albums={} artists={} playlists={}",
            search.top.len(),
            search.songs.len(),
            search.albums.len(),
            search.artists.len(),
            search.playlists.len()
        );
        assert!(!search.songs.is_empty());
        assert!(!search.albums.is_empty());

        let album_id = &search.albums[0].id;
        let album = catalog.album(album_id).await.unwrap();
        println!("album {:?} tracks={}", album.header.title, album.tracks.len());
        assert!(!album.tracks.is_empty());

        if let Some(artist_item) = search.artists.first() {
            let artist = catalog.artist(&artist_item.id).await.unwrap();
            println!(
                "artist {:?} top_songs={} shelves={}",
                artist.name,
                artist.top_songs.len(),
                artist.shelves.len()
            );
            assert!(!artist.name.is_empty());
        }

        let suggestions = catalog.suggestions("daft p").await.unwrap();
        println!("suggestions queries={}", suggestions.queries.len());
        assert!(!suggestions.queries.is_empty());
    }

    fn dummy_playlist(id: &str) -> MusicItem {
        MusicItem {
            kind: types::ItemKind::Playlist,
            id: id.to_string(),
            title: format!("Playlist {id}"),
            subtitle: String::new(),
            artists: Vec::new(),
            album: None,
            thumbnail: None,
            wide: false,
            duration_sec: None,
            explicit: false,
        }
    }

    #[test]
    fn merge_search_playlists_prioritizes_featured_dedupes_and_caps() {
        let featured = vec![dummy_playlist("f1"), dummy_playlist("f2")];
        let main = vec![dummy_playlist("f2"), dummy_playlist("m1")];
        let community: Vec<MusicItem> = (0..20)
            .map(|i| dummy_playlist(&format!("c{i}")))
            .chain(std::iter::once(dummy_playlist("f1")))
            .collect();

        let merged = merge_search_playlists(featured, main, community);
        let ids: Vec<&str> = merged.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(merged.len(), 23);
        assert_eq!(&ids[..4], &["f1", "f2", "m1", "c0"]);
    }

    #[test]
    fn merge_search_playlists_ranks_by_view_count() {
        let mut low = dummy_playlist("low");
        low.subtitle = "User · 12K views".into();
        let mut high = dummy_playlist("high");
        high.subtitle = "Curator · 2.4M views".into();
        let mut mid = dummy_playlist("mid");
        mid.subtitle = "Someone · 450,000 plays".into();
        let merged = merge_search_playlists(vec![low], vec![mid], vec![high]);
        let ids: Vec<&str> = merged.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["high", "mid", "low"]);
    }

    #[test]
    fn popular_playlists_query_and_title_handles_region_and_worldwide() {
        let (f, c, title) = popular_playlists_query_and_title("PH", "Philippines");
        assert_eq!(f, "top hits Philippines");
        assert_eq!(c, "viral hits Philippines");
        assert_eq!(title, "Popular playlists in Philippines");

        let (f, c, title) = popular_playlists_query_and_title("ZZ", "the world");
        assert_eq!(f, "top hits worldwide");
        assert_eq!(c, "viral hits");
        assert_eq!(title, "Popular playlists worldwide");
    }
}
