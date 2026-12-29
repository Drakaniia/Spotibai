//! The Rust port of `src/lyrics/sources.ts`.

#![forbid(unsafe_code)]

use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::LazyLock;

const SOURCES: &str = "\
lrc-red\tlrc.red\tApple timings by recording, syllable by syllable\t1
bini\tBiniLyrics\tThe same Apple timings, matched on the recording itself\t1
better-lyrics\tBetterLyrics\tApple Music timings, word by word\t1
better-lyrics-portato\tBetterLyrics Portato\tQQ Music karaoke timings through BetterLyrics\t1
paxsenix\tPaxSenix\tApple Music timings through the original keyless provider\t1
paxsenix-spotify\tPaxSenix: Spotify\tSpotify lyrics with PaxSenix fallback; API key required\t0
paxsenix-musixmatch\tPaxSenix: Musixmatch\tMusixmatch timings with PaxSenix fallback; API key required\t1
lyrics-plus\tLyricsPlus\tSyllable by syllable, on community mirrors\t1
unison\tUnison\tContributed by listeners, so it has what nobody licensed\t1
youtube-captions\tYouTube captions\tTimed captions matched to the exact playing video\t0
youtube-music\tYouTube Music\tSynced or plain lyrics from the playing video\u{2019}s Lyrics tab\t0
kugou\tKuGou\tWhole lines, strong outside the English catalogue\t0
lrclib\tLRCLIB\tWhole lines only, and always up\t0
musixmatch\tMusixmatch\tWhole lines, from the biggest lyrics database there is\t0
genius\tGenius\tPlain text fallback, massive web catalogue\t0";

fn source_rows() -> impl Iterator<Item = (&'static str, &'static str, &'static str, bool)> {
    SOURCES.lines().map(|l| {
        let mut p = l.split('\t');
        (
            p.next().unwrap(),
            p.next().unwrap(),
            p.next().unwrap(),
            p.next() == Some("1"),
        )
    })
}

const WS: &str = "[\u{0009}-\u{000D} \u{00A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";

fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| matches!(c, '\u{0009}'..='\u{000D}' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'))
}

static CREDITS: LazyLock<[Regex; 4]> = LazyLock::new(|| {
    [
        format!(r"(?i){WS}*[\(\[]{WS}*(?:feat|ft|featuring|with)\b[^)\]]*[\)\]]"),
        format!(r"(?i){WS}+(?:feat|ft|featuring)\.?{WS}+[^\n\r\u{{2028}}\u{{2029}}]*$"),
        format!(r"(?i){WS}*[\(\[]{WS}*(?:official{WS}*)?(?:music{WS}*)?(?:video|audio|visuali[sz]er|lyrics?{WS}*video|lyrics?|m/?v|hd|hq|4k|full{WS}*song){WS}*[\)\]]"),
        format!(r"(?i){WS}*[\(\[]{WS}*official{WS}*[\)\]]"),
    ]
    .map(|p| Regex::new(&p).unwrap())
});
static MULTI_WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("{WS}+")).unwrap());

/// Port of `sourceById` (`src/lyrics/sources.ts:26`).
pub fn source_by_id(id: String) -> Result<Value, String> {
    Ok(match source_rows().find(|(sid, ..)| *sid == id) {
        Some((id, label, detail, word_synced)) => {
            json!({ "id": id, "label": label, "detail": detail, "wordSynced": word_synced })
        }
        None => crate::util::js::undefined(),
    })
}

/// Port of `orderedSources` (`src/lyrics/sources.ts:33`).
pub fn ordered_sources(saved: Vec<String>) -> Result<Vec<Value>, String> {
    let offered: Vec<&str> = source_rows().map(|(id, ..)| id).collect();
    let mut seen = HashSet::new();
    let mut result: Vec<String> = saved
        .into_iter()
        .filter(|id| seen.insert(id.clone()) && offered.contains(&id.as_str()))
        .collect();
    for (index, &id) in offered.iter().enumerate() {
        if result.iter().any(|r| r == id) {
            continue;
        }
        let pos = offered[..index]
            .iter()
            .rev()
            .find(|&&b| result.iter().any(|r| r == b))
            .map_or(0, |&b| {
                result.iter().position(|r| r == b).map_or(0, |i| i + 1)
            });
        result.insert(pos, id.to_string());
    }
    Ok(result.into_iter().map(Value::String).collect())
}

/// Port of `forLyricsSearch` (`src/lyrics/sources.ts:54`).
pub fn for_lyrics_search(title: String) -> Result<String, String> {
    let name = CREDITS.iter().fold(title.clone(), |acc, re| {
        re.replace_all(&acc, " ").into_owned()
    });
    let collapsed = MULTI_WS.replace_all(&name, " ");
    let cleaned = js_trim(js_trim(&collapsed).trim_end_matches([',', '-', '\u{2013}', '\u{2014}']));
    Ok(if cleaned.is_empty() {
        js_trim(&title)
    } else {
        cleaned
    }
    .to_string())
}

/// Port of `artistForLyricsSearch` (`src/lyrics/sources.ts:62`).
pub fn artist_for_lyrics_search(artist: String) -> Result<String, String> {
    let trimmed = js_trim(artist.strip_suffix(" - Topic").unwrap_or(&artist));
    Ok(if trimmed.is_empty() {
        js_trim(&artist)
    } else {
        trimmed
    }
    .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        assert_eq!(
            for_lyrics_search("Song (feat. A) [Official Video]".into()).unwrap(),
            "Song"
        );
        assert_eq!(
            artist_for_lyrics_search("Artist - Topic".into()).unwrap(),
            "Artist"
        );
        assert_eq!(ordered_sources(vec!["genius".into()]).unwrap().len(), 15);
        assert!(source_by_id("lrclib".into()).unwrap().is_object());
        assert!(crate::util::js::is_undefined(
            &source_by_id("nope".into()).unwrap()
        ));
    }
}
