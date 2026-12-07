//! Local-network casting to Chromecast (CASTV2 over TLS) and DLNA (UPnP AVTransport) devices,
//! backed by an ephemeral local HTTP range server so renderers can play and seek local files or
//! authenticated YouTube Music streams.

pub mod chromecast;
pub mod discovery;
pub mod dlna;
pub mod frames;
pub mod server;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CastError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("cast frame error: {0}")]
    Frame(#[from] frames::FrameError),
    #[error("cast error: {0}")]
    Protocol(String),
    #[error("timed out waiting for cast device")]
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CastKind {
    Chromecast,
    Dlna,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CastTarget {
    pub id: String,
    pub name: String,
    pub kind: CastKind,
    pub host: String,
    pub port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rendering_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CastMedia {
    pub id: String,
    pub url: String,
    pub content_type: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub image_url: Option<String>,
    pub duration_ms: i64,
    pub live: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RemoteState {
    Idle,
    Loading,
    Buffering,
    Playing,
    Paused,
    Finished,
    Error,
    Gone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteStatus {
    pub state: RemoteState,
    pub position_ms: i64,
    pub volume: f32,
    pub media_id: Option<String>,
}

impl Default for RemoteStatus {
    fn default() -> Self {
        Self {
            state: RemoteState::Idle,
            position_ms: 0,
            volume: 1.0,
            media_id: None,
        }
    }
}
