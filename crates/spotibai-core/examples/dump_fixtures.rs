//! Captures live catalog/lyrics responses as JSON fixtures for the browser mock IPC
//! (`src/lib/ipc/mock/fixtures/`). Run: `cargo run -p spotibai-core --example dump_fixtures`.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use spotibai_core::catalog::CatalogService;
use spotibai_core::innertube::InnertubeClient;
use spotibai_core::lyrics::providers::{LyricsQuery, LyricsRepository};

const MAX_BYTES: usize = 200 * 1024;

fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/lib/ipc/mock/fixtures")
}

fn truncate_arrays(v: &mut Value, max: usize) {
    match v {
        Value::Array(a) => {
            a.truncate(max);
            a.iter_mut().for_each(|x| truncate_arrays(x, max));
        }
        Value::Object(o) => o.values_mut().for_each(|x| truncate_arrays(x, max)),
        _ => {}
    }
}

fn write<T: Serialize>(name: &str, data: &T) -> Value {
    let mut v = serde_json::to_value(data).expect("serialize");
    let mut max = 60;
    let mut text = serde_json::to_string_pretty(&v).unwrap();
    while text.len() >= MAX_BYTES && max > 2 {
        max = max * 2 / 3;
        truncate_arrays(&mut v, max);
        text = serde_json::to_string_pretty(&v).unwrap();
    }
    std::fs::write(out_dir().join(format!("{name}.json")), text + "\n").expect("write fixture");
    println!("wrote {name}.json");
    v
}

fn first_id(results: &Value, list: &str, title_contains: &str) -> Option<String> {
    let items = results[list].as_array()?;
    items
        .iter()
        .find(|i| {
            i["title"]
                .as_str()
                .is_some_and(|t| t.to_lowercase().contains(&title_contains.to_lowercase()))
        })
        .or_else(|| items.first())
        .and_then(|i| i["id"].as_str().map(str::to_owned))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(out_dir())?;
    let catalog = CatalogService::new(InnertubeClient::new());

    let home = catalog.home().await?;
    let token = home.continuation.clone();
    write("home", &home);
    if let Some(token) = token {
        write("home_continuation", &catalog.home_continuation(&token).await?);
    }

    let explore = write("explore", &catalog.explore().await?);
    let category = explore["categories"]
        .as_array()
        .and_then(|groups| groups.iter().find_map(|g| g["categories"].as_array()?.first().cloned()))
        .ok_or("explore has no categories")?;
    let browse = catalog
        .browse(
            category["link"]["browseId"].as_str().unwrap_or_default(),
            category["link"]["params"].as_str(),
            category["title"].as_str().unwrap_or("Mood"),
        )
        .await?;
    write("browse", &browse);

    let search = write("search", &catalog.search("the weeknd").await?);
    write("suggestions", &catalog.suggestions("the w").await?);

    let after_hours = catalog.search("the weeknd after hours album").await?;
    let after_hours = serde_json::to_value(&after_hours)?;
    let album_id = first_id(&after_hours, "albums", "after hours").ok_or("no album")?;
    write("album", &catalog.album(&album_id).await?);

    let artist_id = first_id(&search, "artists", "the weeknd").ok_or("no artist")?;
    write("artist", &catalog.artist(&artist_id).await?);

    let playlist_id = first_id(&search, "playlists", "").ok_or("no playlist")?;
    write("playlist", &catalog.playlist(&playlist_id).await?);

    let lyrics = LyricsRepository::new()
        .lookup(&LyricsQuery {
            video_id: "4NRXx6U8ABQ".into(),
            title: "Blinding Lights".into(),
            artist: "The Weeknd".into(),
            duration_ms: 200_000,
            album: Some("After Hours".into()),
            isrc: None,
        })
        .await
        .ok_or("no lyrics")?;
    write("lyrics", &lyrics);
    Ok(())
}
