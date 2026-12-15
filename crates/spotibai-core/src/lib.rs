pub mod blend;
pub mod cast;
pub mod catalog;
pub mod credits;
pub mod dj;
pub mod downloads;
pub mod innertube;
pub mod library;
pub mod local_audio;
pub mod lyrics;
pub mod podcasts;
pub mod queue;
pub mod radio;
pub mod recognize;
pub mod recs;
pub mod spotify;
pub mod stats;
pub mod together;
pub(crate) mod util;

#[cfg(test)]
mod ported_integration_tests {
    use serde_json::json;

    use crate::{catalog, credits, lyrics, queue};

    #[test]
    fn credits_split_and_segment() {
        assert_eq!(credits::normalized_artist_name("ROSÉ ".into()).unwrap(), "rose");
        assert!(credits::is_exact_artist_match("Rosé".into(), "rose".into()).unwrap());
        let list = credits::artist_credits("Daft Punk, Pharrell Williams".into(), vec![]).unwrap();
        assert_eq!(list.len(), 2);
        let segs = credits::credit_segments("Daft Punk & Pharrell Williams".into(), list).unwrap();
        assert_eq!(segs.len(), 3);
    }

    #[test]
    fn queue_builder_and_timeline_work_together() {
        let a = json!({ "videoId": "a", "title": "One More Time", "artists": [{ "name": "Daft Punk", "id": null }] });
        let b = json!({ "videoId": "b", "title": "One More Time (Official Video)", "artists": [{ "name": "Daft Punk - Topic", "id": null }] });
        assert!(queue::builder::is_same_recording(a.clone(), b).unwrap());

        let plan = queue::timeline::compute_jump_order(
            vec!["context".into(), "user".into(), "context".into()],
            0.0,
            2.0,
        )
        .unwrap()
        .unwrap();
        assert_eq!(plan["isPureSeek"], false);
        assert_eq!(plan["order"], json!([0, 2, 1]));
    }

    #[test]
    fn home_shelves_and_mappers_work() {
        let unknown = json!({
            "musicGridCarouselShelfViewModel": {
                "header": { "title": { "content": "Quick picks" } },
                "items": [{ "musicTwoRowItemRenderer": { "title": { "runs": [{ "text": "Song" }] } } }]
            }
        });
        let tidied = catalog::home_shelves::readable_section(unknown).unwrap().unwrap();
        assert!(tidied.get("musicCarouselShelfRenderer").is_some());
        assert_eq!(catalog::mappers::argb_to_css(0xff43348a_u32 as f64).unwrap(), "rgb(67, 52, 138)");
    }

    #[test]
    fn lyrics_pipeline_roundtrips() {
        assert_eq!(
            lyrics::sources::for_lyrics_search("Blinding Lights (Official Video)".into()).unwrap(),
            "Blinding Lights"
        );
        let parsed = lyrics::parse::parse_lrc("[00:05.00]Hello\n[00:10.00]World (yeah)".into()).unwrap();
        let with_bg = lyrics::model::with_background_vocals(parsed).unwrap();
        let doc = lyrics::ttml::write_ttml(with_bg, Some("en".into())).unwrap();
        assert!(doc.contains("Hello"));
        assert!(doc.contains("World"));
    }
}
