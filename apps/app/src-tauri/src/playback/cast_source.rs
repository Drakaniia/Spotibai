//! Audio sources for casting: local downloads, radio streams and resolved YouTube streams.

use super::*;

impl PlaybackController {
    pub async fn resolve_cast_source(&self, track: &Track) -> Result<ResolvedCastAudio, String> {
        match &track.source {
            Some(TrackSource::Url { url, headers, live }) => {
                return Ok(ResolvedCastAudio::Web {
                    url: url.clone(),
                    headers: headers.clone(),
                    content_type: guess_mime_from_url(url),
                    live: *live,
                });
            }
            Some(TrackSource::File { path }) => {
                let pb = PathBuf::from(path);
                let ct = guess_mime_from_path(&pb);
                return Ok(ResolvedCastAudio::File {
                    path: pb,
                    content_type: ct,
                });
            }
            None if is_radio_id(&track.video_id) => {
                let station = self
                    .inner
                    .library
                    .find_radio_station(&track.video_id)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| "radio station not found".to_string())?;
                return Ok(ResolvedCastAudio::Web {
                    content_type: guess_mime_from_url(&station.stream_url),
                    url: station.stream_url,
                    headers: Default::default(),
                    live: true,
                });
            }
            None => {}
        }

        if let Some(local_url) = self.inner.downloads.resolve_local_audio(&track.video_id) {
            if let Ok(parsed) = url::Url::parse(&local_url) {
                if let Ok(pb) = parsed.to_file_path() {
                    return Ok(ResolvedCastAudio::File {
                        content_type: guess_mime_from_path(&pb),
                        path: pb,
                    });
                }
            }
        }

        let po_token = self.inner.state.lock().unwrap().po_token.clone();
        let stream = self
            .inner
            .innertube
            .resolve_stream(&track.video_id, po_token.as_ref())
            .await
            .map_err(|e| e.to_string())?;
        let ct = stream
            .mime_type
            .split(';')
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("audio/mp4")
            .to_string();
        Ok(ResolvedCastAudio::Web {
            url: stream.url,
            headers: stream.headers,
            content_type: ct,
            live: false,
        })
    }
}

fn guess_mime_from_path(path: &std::path::Path) -> String {
    match path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("m4a" | "mp4") => "audio/mp4".into(),
        Some("webm") => "audio/webm".into(),
        Some("mp3") => "audio/mpeg".into(),
        Some("flac") => "audio/flac".into(),
        Some("ogg" | "opus") => "audio/ogg".into(),
        _ => "audio/mp4".into(),
    }
}

fn guess_mime_from_url(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    if lower.contains(".mp3") {
        "audio/mpeg".into()
    } else if lower.contains(".ogg") || lower.contains(".opus") {
        "audio/ogg".into()
    } else if lower.contains(".flac") {
        "audio/flac".into()
    } else if lower.contains(".webm") {
        "audio/webm".into()
    } else if lower.contains(".m4a") || lower.contains(".aac") {
        "audio/mp4".into()
    } else {
        "audio/mpeg".into()
    }
}
