//! Matches a song named elsewhere (title + artist) to a YouTube Music song.
//! Port of `matchTrack` in `apps/app/src/lib/features/playlistImport/spotifyExport.ts`.

use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::catalog::types::{ItemKind, MusicItem};

static FEAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*(?:[(\[]\s*(?:feat\.?|ft\.?|featuring)\s+[^\])]+[\])]|-\s*(?:feat\.?|ft\.?|featuring)\s+.+)$")
        .unwrap()
});
static REMASTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*(?:[(\[]\s*(?:\d{4}\s+)?remaster(?:ed)?(?:\s+\d{4}|\s+version)?\s*[\])]|-\s*(?:\d{4}\s+)?remaster(?:ed)?(?:\s+\d{4}|\s+version)?)\s*$")
        .unwrap()
});

/// Lowercase, accents stripped, punctuation collapsed to single spaces.
pub fn normalize(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut gap = false;
    for c in value.nfkd().flat_map(char::to_lowercase) {
        if is_combining_mark(c) {
            continue;
        }
        if c.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

fn recording_title(title: &str) -> String {
    let title = FEAT.replace(title, "");
    let title = REMASTER.replace(&title, "");
    normalize(&FEAT.replace(&title, ""))
}

/// The official song for `title` by `artist`, preferring the same album.
/// Videos, covers and other artists' uploads never match.
pub fn best_match(
    title: &str,
    artist: &str,
    album: &str,
    candidates: Vec<MusicItem>,
) -> Option<MusicItem> {
    let title = recording_title(title);
    let artist = normalize(artist);
    if title.is_empty() || artist.is_empty() {
        return None;
    }
    let mut matches: Vec<MusicItem> = candidates
        .into_iter()
        .filter(|item| {
            if item.kind != ItemKind::Song || recording_title(&item.title) != title {
                return false;
            }
            let names: Vec<String> = item.artists.iter().map(|a| normalize(&a.name)).collect();
            names.contains(&artist) || names.join(" ") == artist
        })
        .collect();
    if matches.is_empty() {
        return None;
    }
    let album = normalize(album);
    let pick = matches
        .iter()
        .position(|item| {
            !album.is_empty() && item.album.as_ref().is_some_and(|a| normalize(&a.name) == album)
        })
        .unwrap_or(0);
    Some(matches.swap_remove(pick))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::types::{AlbumRef, ArtistRef};

    fn item(kind: ItemKind, id: &str, title: &str, artist: &str, album: &str) -> MusicItem {
        MusicItem {
            kind,
            id: id.into(),
            title: title.into(),
            subtitle: String::new(),
            artists: vec![ArtistRef { name: artist.into(), id: None }],
            album: Some(AlbumRef { name: album.into(), id: None }),
            thumbnail: None,
            wide: false,
            duration_sec: None,
            explicit: false,
        }
    }

    #[test]
    fn picks_the_artists_song_and_skips_videos_and_covers() {
        let candidates = vec![
            item(ItemKind::Video, "v", "Get Lucky", "Daft Punk", ""),
            item(ItemKind::Song, "cover", "Get Lucky", "Some Cover Band", "Covers"),
            item(ItemKind::Song, "single", "Get Lucky (Radio Edit)", "Daft Punk", "Get Lucky"),
            item(ItemKind::Song, "single2", "Get Lucky", "Daft Punk", "Get Lucky"),
            item(ItemKind::Song, "album", "Get Lucky", "Daft Punk", "Random Access Memories"),
        ];
        let found = best_match(
            "Get Lucky (feat. Pharrell Williams)",
            "Daft Punk",
            "Random Access Memories",
            candidates.clone(),
        );
        assert_eq!(found.unwrap().id, "album");
        assert_eq!(best_match("Get Lucky", "Daft Punk", "Other", candidates.clone()).unwrap().id, "single2");
        assert!(best_match("Get Lucky", "Pharrell Williams", "", candidates).is_none());
    }

    #[test]
    fn normalizes_accents_and_punctuation() {
        assert_eq!(normalize("  Beyoncé — HALO! "), "beyonce halo");
        assert_eq!(recording_title("Come Together - Remastered 2009"), "come together");
    }
}
