use std::fs;

use spotibai_core::catalog::types::Track;
use spotibai_core::library::{DownloadState, DownloadedList, LibraryStore};

use super::helpers::*;
use super::types::*;

#[test]
fn parses_spotify_and_youtube_links() {
    let (kind, id) = parse_spotify_link(
        "https://open.spotify.com/intl-en/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc",
    )
    .unwrap();
    assert_eq!(kind, "playlist");
    assert_eq!(id, "37i9dQZF1DXcBWIGoYBM5M");
    assert_eq!(
        parse_spotify_link("spotify:track:4uLU6hMCjMI75M1A2tKUQC"),
        Some(("track".into(), "4uLU6hMCjMI75M1A2tKUQC".into()))
    );
    assert!(parse_spotify_link("https://evil.com/track/123").is_none());

    assert!(matches!(
        parse_youtube_link("https://music.youtube.com/watch?v=dQw4w9WgXcQ"),
        Some(YoutubeTarget::Video(id)) if id == "dQw4w9WgXcQ"
    ));
    assert!(matches!(
        parse_youtube_link("https://music.youtube.com/playlist?list=PL123456"),
        Some(YoutubeTarget::Playlist(id)) if id == "PL123456"
    ));
}

#[test]
fn validates_audio_ids_and_ranges() {
    assert_eq!(
        parse_local_audio_id("https://open.spotify.com/__spotibai_audio/abc_123-XYZ?t=1"),
        Some("abc_123-XYZ".into())
    );
    assert!(parse_local_audio_id("https://open.spotify.com/__spotibai_audio/..").is_none());
    assert_eq!(parse_range_u64("bytes=10-19", 100), Some((10, 19)));
    assert_eq!(parse_range_u64("bytes=90-", 100), Some((90, 99)));
    assert_eq!(parse_range_u64("bytes=-10", 100), Some((90, 99)));
    assert_eq!(parse_range_u64("bytes=100-120", 100), None);
}

#[test]
fn parses_spotify_embed_next_data() {
    let html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"My List","subtitle":"Owner","coverArt":{"sources":[{"url":"https://i.scdn.co/image/abc"}]},"trackList":[{"title":"Song A","subtitle":"Artist A","duration":185000,"uri":"spotify:track:111"}]}}}}}}</script></html>"#;
    let preview = parse_spotify_next_data("playlist", "pl1", html).unwrap();
    assert_eq!(preview.title, "My List");
    assert_eq!(preview.tracks.len(), 1);
    assert_eq!(preview.tracks[0].title, "Song A");
    assert_eq!(preview.tracks[0].duration_sec, Some(185));
    assert_eq!(preview.tracks[0].thumbnail, None);
}

#[test]
fn formats_track_filenames_and_parses_spotify_ids() {
    assert_eq!(
        format_track_filename("Soapdish", "Tensionado", "m4a", "abc123"),
        "Soapdish - Tensionado.m4a"
    );
    assert_eq!(
        format_track_filename("A/B:C", "Song?*", "m4a", "abc123"),
        "A_B_C - Song__.m4a"
    );
    assert_eq!(
        format_track_filename("", "Solo Song", "m4a", "abc123"),
        "Solo Song.m4a"
    );
    assert_eq!(
        parse_spotify_track_id("sp:4iV5W9uYEdYUVa79Axb7Rh"),
        Some("4iV5W9uYEdYUVa79Axb7Rh".into())
    );
    assert_eq!(
        parse_spotify_track_id("spotify:track:4iV5W9uYEdYUVa79Axb7Rh"),
        Some("4iV5W9uYEdYUVa79Axb7Rh".into())
    );
    assert_eq!(parse_spotify_track_id("invalid"), None);
}

#[test]
fn deserializes_enqueue_batch_camel_case_spotify_tracks() {
    let json = r#"{"id":"dl_1","action":"enqueue_batch","tracks":[],"spotifyTracks":[{"title":"Song A","artist":"Artist A","durationSec":185}]}"#;
    let env: BridgeEnvelope = serde_json::from_str(json).unwrap();
    match env.command {
        Command::EnqueueBatch { spotify_tracks, .. } => {
            assert_eq!(spotify_tracks.len(), 1);
            assert_eq!(spotify_tracks[0].title, "Song A");
            assert_eq!(spotify_tracks[0].duration_sec, Some(185));
        }
        other => panic!("unexpected command: {other:?}"),
    }
}

#[test]
fn deserializes_playlist_enqueue_batch_with_multiple_tracks() {
    let json = r#"{
        "id": "dl_batch",
        "action": "enqueue_batch",
        "list": {
            "id": "youtube:playlist:PL123456",
            "kind": "playlist",
            "title": "Test Mix",
            "subtitle": "Owner",
            "thumbnail": null,
            "meta": "3 tracks"
        },
        "tracks": [
            {"videoId": "vid_0000001", "title": "Track 1", "artists": [{"name": "Artist 1"}], "explicit": false},
            {"videoId": "vid_0000002", "title": "Track 2", "artists": [{"name": "Artist 2"}], "explicit": false}
        ],
        "spotifyTracks": [
            {"title": "Track 3", "artist": "Artist 3", "album": null, "durationSec": 210, "thumbnail": null},
            {"title": "Track 4", "artist": "Artist 4", "durationSec": 190}
        ]
    }"#;
    let env: BridgeEnvelope = serde_json::from_str(json).unwrap();
    match env.command {
        Command::EnqueueBatch {
            list,
            tracks,
            spotify_tracks,
        } => {
            let list = list.expect("expected list metadata");
            assert_eq!(list.id, "youtube:playlist:PL123456");
            assert_eq!(list.kind, "playlist");
            assert_eq!(tracks.len(), 2);
            assert_eq!(tracks[0].video_id, "vid_0000001");
            assert_eq!(tracks[1].video_id, "vid_0000002");
            assert_eq!(spotify_tracks.len(), 2);
            assert_eq!(spotify_tracks[0].title, "Track 3");
            assert_eq!(spotify_tracks[1].duration_sec, Some(190));
        }
        other => panic!("unexpected command: {other:?}"),
    }
}

#[test]
fn parses_spotify_embed_next_data_multiple_tracks() {
    let html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Multi List","subtitle":"Owner","coverArt":{"sources":[{"url":"https://i.scdn.co/image/abc"}]},"trackList":[{"title":"Song 1","subtitle":"Artist 1","duration":180000,"uri":"spotify:track:111"},{"title":"Song 2","subtitle":"Artist 2","duration":200000,"uri":"spotify:track:222"},{"title":"Song 3","subtitle":"Artist 3","duration":220000,"uri":"spotify:track:333"}]}}}}}}</script></html>"#;
    let preview = parse_spotify_next_data("playlist", "pl_multi", html).unwrap();
    assert_eq!(preview.title, "Multi List");
    assert_eq!(preview.tracks.len(), 3);
    let titles: Vec<&str> = preview.tracks.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(titles, vec!["Song 1", "Song 2", "Song 3"]);
    assert_eq!(preview.tracks[2].duration_sec, Some(220));
}

#[test]
fn library_queues_multiple_tracks_and_persists_playlist() {
    let tmp_dir = std::env::temp_dir().join(format!("spotibai_dl_test_{}", now_millis()));
    fs::create_dir_all(&tmp_dir).unwrap();
    let db_path = tmp_dir.join("test_downloads.db");
    let store = LibraryStore::open(&db_path).unwrap();

    let tracks: Vec<Track> = (1..=4)
        .map(|i| Track {
            video_id: format!("vid_test_{i:02}"),
            title: format!("Song {i}"),
            artists: vec![],
            album: None,
            duration_sec: Some(180 + i as u32),
            thumbnail: None,
            explicit: false,
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        })
        .collect();

    for track in &tracks {
        store.enqueue_download(track, false).unwrap();
    }
    store.enqueue_download(&tracks[0], false).unwrap();

    let entries = store.list_downloads().unwrap();
    assert_eq!(entries.len(), 4);
    assert!(entries.iter().all(|e| e.state == DownloadState::Queued));

    let list = DownloadedList {
        id: "youtube:playlist:PL_multi".into(),
        kind: "playlist".into(),
        title: "Multi Playlist".into(),
        subtitle: "Tester".into(),
        thumbnail: None,
        meta: "4 tracks".into(),
        tracks: tracks.clone(),
        added_at: now_millis(),
    };
    store.upsert_downloaded_list(&list).unwrap();

    let lists = store.list_downloaded_lists().unwrap();
    assert_eq!(lists.len(), 1);
    assert_eq!(lists[0].tracks.len(), 4);

    let removed = store.remove_downloaded_list(&list.id).unwrap().unwrap();
    assert_eq!(removed.tracks.len(), 4);
    assert!(store.list_downloaded_lists().unwrap().is_empty());

    drop(store);
    let _ = fs::remove_dir_all(&tmp_dir);
}
