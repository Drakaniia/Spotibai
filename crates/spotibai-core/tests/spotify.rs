use spotibai_core::spotify::{Callback, LibrarySection, parse_callback, pkce_challenge};
use url::Url;

#[test]
fn pkce_matches_the_rfc_vector() {
    assert_eq!(
        pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn callback_only_accepts_matching_state_and_one_result() {
    let parse = |query: &str| {
        let url = Url::parse(&format!("http://127.0.0.1:8910/spotify/callback?{query}")).unwrap();
        parse_callback(&url, "expected")
    };
    assert_eq!(
        parse("code=granted&state=expected"),
        Some(Callback::Code("granted".into()))
    );
    assert_eq!(
        parse("error=access_denied&state=expected"),
        Some(Callback::Denied)
    );
    for query in [
        "code=granted",
        "code=granted&state=wrong",
        "code=one&code=two&state=expected",
        "code=granted&error=access_denied&state=expected",
        "state=expected&state=expected&code=granted",
    ] {
        assert_eq!(parse(query), None, "{query}");
    }
}

#[test]
fn playlist_pages_support_both_quota_modes_and_skip_unavailable_items() {
    let page = serde_json::json!({
        "items": [
            { "item": { "id": "One", "type": "track", "name": "First", "artists": [{"name": "Artist"}] } },
            { "track": { "id": "Two", "type": "episode", "name": "Second" } },
            { "item": null },
            { "item": { "id": "Three", "is_local": true, "name": "Local" } }
        ],
        "next": "https://api.spotify.com/v1/playlists/Example/items?offset=50&limit=50"
    });
    let parsed = LibrarySection::PlaylistTracks
        .parse_page(page, Some("Example"), 0)
        .unwrap();
    assert_eq!(parsed.next_offset, Some(50));
    assert_eq!(parsed.items.len(), 2);
    assert_eq!(parsed.items[0].subtitle, "Artist");
    assert_eq!(parsed.items[1].url, "https://open.spotify.com/episode/Two");
}
