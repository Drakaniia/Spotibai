use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use spotibai_core::innertube::parser;
use spotibai_core::library::DownloadState;

use super::helpers::{format_track_filename, is_playlist_mosaic_url, join_artists, mime_for_path};
use super::tagger::finalize_track_file;
use super::DownloadService;

impl DownloadService {
    pub(super) fn spawn_backfill(&self) {
        let svc = self.clone();
        tauri::async_runtime::spawn(async move {
            // Let the UI finish initial paint before running background metadata/file migration.
            tokio::time::sleep(Duration::from_secs(2)).await;

            let mut updated_thumbs: HashMap<String, String> = HashMap::new();
            let mut fixed_any = false;

            let bad_playlist_thumbs: HashSet<String> = svc
                .inner
                .library
                .list_downloaded_lists()
                .unwrap_or_default()
                .into_iter()
                .filter(|l| l.kind == "playlist")
                .filter_map(|l| l.thumbnail)
                .collect();

            if let Ok(lists) = svc.inner.library.list_downloaded_lists() {
                for mut list in lists {
                    if list.kind != "playlist" {
                        continue;
                    }
                    let list_thumb = list.thumbnail.clone();
                    let mut list_changed = false;
                    for track in &mut list.tracks {
                        let needs_thumb = match track.thumbnail.as_deref() {
                            None => true,
                            Some(u) => {
                                u.trim().is_empty()
                                    || is_playlist_mosaic_url(u)
                                    || list_thumb.as_deref() == Some(u)
                                    || bad_playlist_thumbs.contains(u)
                            }
                        };
                        if !needs_thumb {
                            continue;
                        }
                        let vid = track.video_id.clone();
                        let real = if let Some(cached) = updated_thumbs.get(&vid) {
                            Some(cached.clone())
                        } else {
                            let from_entry = svc
                                .inner
                                .library
                                .get_download(&vid)
                                .ok()
                                .flatten()
                                .and_then(|e| e.track.thumbnail)
                                .filter(|u| {
                                    !u.trim().is_empty()
                                        && !is_playlist_mosaic_url(u)
                                        && !bad_playlist_thumbs.contains(u)
                                });
                            let resolved = match from_entry {
                                Some(u) => Some(u),
                                None => svc.resolve_real_yt_thumbnail(&vid).await,
                            };
                            if let Some(ref u) = resolved {
                                updated_thumbs.insert(vid.clone(), u.clone());
                            }
                            resolved
                        };
                        if let Some(new_thumb) = real {
                            track.thumbnail = Some(new_thumb);
                            list_changed = true;
                            if let Ok(Some(entry)) = svc.inner.library.get_download(&vid) {
                                let mut updated_track = entry.track;
                                updated_track.thumbnail = track.thumbnail.clone();
                                let _ = svc.inner.library.enqueue_download(&updated_track, false);
                            }
                        }
                    }
                    if list_changed {
                        let _ = svc.inner.library.upsert_downloaded_list(&list);
                        fixed_any = true;
                    }
                }
            }

            if fixed_any {
                svc.emit_snapshot();
            }

            let downloads_dir = svc.current_downloads_dir();
            let entries = svc.inner.library.list_downloads().unwrap_or_default();
            let mut migrated = 0usize;
            for entry in entries {
                if entry.state != DownloadState::Done {
                    continue;
                }
                let Some(ref file_path_str) = entry.file_path else {
                    continue;
                };
                let current_path = PathBuf::from(file_path_str);
                if !current_path.is_file() || !svc.is_inside_downloads_dir(&current_path) {
                    continue;
                }
                let is_m4a = current_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("m4a"));
                let thumb_updated = updated_thumbs.contains_key(&entry.video_id);
                let artist = join_artists(&entry.track);
                let expected_name =
                    format_track_filename(&artist, &entry.track.title, "m4a", &entry.video_id);
                let is_raw_id_name = current_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s == entry.video_id);
                let matches_expected = current_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n.starts_with(expected_name.trim_end_matches(".m4a")));
                if is_m4a && !is_raw_id_name && matches_expected && !thumb_updated {
                    continue;
                }

                let mut track = entry.track.clone();
                if let Some(new_thumb) = updated_thumbs.get(&entry.video_id) {
                    track.thumbnail = Some(new_thumb.clone());
                } else if track
                    .thumbnail
                    .as_deref()
                    .is_some_and(|u| is_playlist_mosaic_url(u) || bad_playlist_thumbs.contains(u))
                {
                    if let Some(real) = svc.resolve_real_yt_thumbnail(&entry.video_id).await {
                        track.thumbnail = Some(real.clone());
                        updated_thumbs.insert(entry.video_id.clone(), real);
                        let _ = svc.inner.library.enqueue_download(&track, false);
                    }
                }

                let fallback_ext = current_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("webm")
                    .to_string();
                let fallback_mime = mime_for_path(&current_path, entry.mime_type.as_deref());
                if let Ok(finalized) = finalize_track_file(
                    &svc.inner.web_http,
                    &downloads_dir,
                    &current_path,
                    &fallback_ext,
                    fallback_mime,
                    &track,
                    Some(&current_path),
                )
                .await
                {
                    let _ = svc.inner.library.mark_download_done(
                        &entry.video_id,
                        &finalized.path.to_string_lossy(),
                        None,
                        finalized.bytes,
                        Some(finalized.mime),
                    );
                    migrated += 1;
                    if migrated % 3 == 0 {
                        svc.emit_snapshot();
                    }
                }
            }

            if migrated > 0 {
                svc.emit_snapshot();
                svc.emit_toast(
                    &format!(
                        "Updated {migrated} downloaded track{}",
                        if migrated == 1 { "" } else { "s" }
                    ),
                    "ok",
                );
            }
        });
    }

    async fn resolve_real_yt_thumbnail(&self, video_id: &str) -> Option<String> {
        let next_resp = self.inner.innertube.next(video_id).await.ok()?;
        let queue = parser::parse_watch_queue(&next_resp);
        queue
            .into_iter()
            .find(|t| t.video_id == video_id)
            .and_then(|t| t.thumbnail)
            .filter(|u| !u.trim().is_empty())
            .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")))
    }
}
