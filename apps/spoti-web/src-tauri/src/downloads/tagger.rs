use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use spotibai_core::catalog::types::Track;

use super::helpers::{join_artists, unique_track_path};

pub(super) struct FinalizedFile {
    pub(super) path: PathBuf,
    pub(super) bytes: u64,
    pub(super) mime: &'static str,
}

fn find_ffmpeg() -> Option<&'static Path> {
    static FFMPEG: OnceLock<Option<PathBuf>> = OnceLock::new();
    FFMPEG
        .get_or_init(|| {
            #[cfg(target_os = "android")]
            {
                None
            }
            #[cfg(not(target_os = "android"))]
            {
                if command_exists("ffmpeg") {
                    return Some(PathBuf::from("ffmpeg"));
                }
                #[cfg(target_os = "windows")]
                {
                    if let Some(profile) = std::env::var_os("USERPROFILE") {
                        let candidate = PathBuf::from(profile).join("bin").join("ffmpeg.exe");
                        if candidate.is_file() {
                            return Some(candidate);
                        }
                    }
                }
                None
            }
        })
        .as_deref()
}

#[cfg(not(target_os = "android"))]
fn command_exists(name: &str) -> bool {
    let mut cmd = Command::new(name);
    cmd.arg("-version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    hide_console(&mut cmd);
    cmd.status().is_ok_and(|s| s.success())
}

#[cfg(target_os = "windows")]
fn hide_console(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(target_os = "windows"))]
fn hide_console(_cmd: &mut Command) {}

fn image_ext_from_bytes(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if bytes.starts_with(b"RIFF") && bytes.len() >= 12 && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        "jpg"
    }
}

async fn download_cover_temp(
    http: &reqwest::Client,
    url: &str,
    dest_stem: &Path,
) -> Option<PathBuf> {
    let resp = http.get(url).send().await.ok()?.error_for_status().ok()?;
    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() || bytes.len() > 10 * 1024 * 1024 {
        return None;
    }
    let ext = image_ext_from_bytes(&bytes);
    let cover_path = dest_stem.with_extension(format!("cover.{ext}"));
    tokio::fs::write(&cover_path, &bytes).await.ok()?;
    Some(cover_path)
}

fn run_ffmpeg_to_m4a(
    ffmpeg: &Path,
    input: &Path,
    cover: Option<&Path>,
    output: &Path,
    title: &str,
    artist: &str,
    album: &str,
) -> Result<(), String> {
    let mut cmd = Command::new(ffmpeg);
    cmd.arg("-y").arg("-loglevel").arg("error").arg("-i").arg(input);
    if let Some(cover_path) = cover {
        cmd.arg("-i").arg(cover_path);
        cmd.arg("-map").arg("0:a:0").arg("-map").arg("1:v:0");
        cmd.arg("-c:v").arg("mjpeg");
        cmd.arg("-disposition:v:0").arg("attached_pic");
    } else {
        cmd.arg("-map").arg("0:a:0");
    }

    // Re-encode only when the input isn't already AAC/M4A; always embed clean tags.
    let is_m4a = input
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("m4a") || e.eq_ignore_ascii_case("mp4"));
    if is_m4a {
        cmd.arg("-c:a").arg("copy");
    } else {
        cmd.arg("-c:a").arg("aac").arg("-b:a").arg("192k");
    }
    cmd.arg("-movflags").arg("+faststart");
    if !title.is_empty() {
        cmd.arg("-metadata").arg(format!("title={title}"));
    }
    if !artist.is_empty() {
        cmd.arg("-metadata").arg(format!("artist={artist}"));
        cmd.arg("-metadata").arg(format!("album_artist={artist}"));
    }
    if !album.is_empty() {
        cmd.arg("-metadata").arg(format!("album={album}"));
    }
    cmd.arg("-f").arg("ipod").arg(output);
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    hide_console(&mut cmd);

    let out = cmd
        .output()
        .map_err(|e| format!("ffmpeg launch failed: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(format!("ffmpeg failed: {}", stderr.trim()))
    }
}

/// Convert audio to `.m4a` with embedded title/artist/album/cover metadata and save as `Artist - Title.m4a`.
/// Falls back to renaming the source file if `ffmpeg` is unavailable.
pub(super) async fn finalize_track_file(
    http: &reqwest::Client,
    downloads_dir: &Path,
    source_path: &Path,
    fallback_ext: &str,
    fallback_mime: &'static str,
    track: &Track,
    current_final_path: Option<&Path>,
) -> Result<FinalizedFile, String> {
    let artist = join_artists(track);
    let title = track.title.trim().to_string();
    let album = track
        .album
        .as_ref()
        .map(|a| a.name.trim().to_string())
        .unwrap_or_default();

    let Some(ffmpeg) = find_ffmpeg() else {
        let target = unique_track_path(
            downloads_dir,
            &artist,
            &title,
            fallback_ext,
            &track.video_id,
            current_final_path,
        );
        if source_path != target {
            tokio::fs::rename(source_path, &target)
                .await
                .map_err(|e| format!("Save failed: {e}"))?;
        }
        let bytes = tokio::fs::metadata(&target)
            .await
            .map(|m| m.len())
            .unwrap_or(0);
        return Ok(FinalizedFile {
            path: target,
            bytes,
            mime: fallback_mime,
        });
    };

    let target = unique_track_path(
        downloads_dir,
        &artist,
        &title,
        "m4a",
        &track.video_id,
        current_final_path,
    );
    let temp_stem = downloads_dir.join(format!(".tag_{}", track.video_id));
    let temp_out = temp_stem.with_extension("m4a.tmp");
    let cover_path = match track
        .thumbnail
        .as_deref()
        .map(str::trim)
        .filter(|s| s.starts_with("http"))
    {
        Some(url) => download_cover_temp(http, url, &temp_stem).await,
        None => None,
    };

    let ffmpeg_buf = ffmpeg.to_path_buf();
    let src_buf = source_path.to_path_buf();
    let out_buf = temp_out.clone();
    let cover_buf = cover_path.clone();
    let title_c = title.clone();
    let artist_c = artist.clone();
    let album_c = album.clone();

    let res = tokio::task::spawn_blocking(move || {
        let first = run_ffmpeg_to_m4a(
            &ffmpeg_buf,
            &src_buf,
            cover_buf.as_deref(),
            &out_buf,
            &title_c,
            &artist_c,
            &album_c,
        );
        if first.is_err() && cover_buf.is_some() {
            // Retry without cover art if the image format couldn't be embedded.
            run_ffmpeg_to_m4a(&ffmpeg_buf, &src_buf, None, &out_buf, &title_c, &artist_c, &album_c)
        } else {
            first
        }
    })
    .await
    .map_err(|e| format!("ffmpeg task failed: {e}"))?;

    if let Some(cp) = cover_path {
        let _ = tokio::fs::remove_file(cp).await;
    }

    if let Err(err) = res {
        let _ = tokio::fs::remove_file(&temp_out).await;
        return Err(err);
    }

    if target.exists() && target != temp_out {
        let _ = tokio::fs::remove_file(&target).await;
    }
    tokio::fs::rename(&temp_out, &target)
        .await
        .map_err(|e| format!("Save failed: {e}"))?;
    if source_path != target {
        let _ = tokio::fs::remove_file(source_path).await;
    }

    let bytes = tokio::fs::metadata(&target)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
    Ok(FinalizedFile {
        path: target,
        bytes,
        mime: "audio/mp4",
    })
}
