//! DLNA (UPnP AVTransport + RenderingControl) cast receiver client.

use std::net::{IpAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use reqwest::Client;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use url::Url;

use super::{CastError, CastMedia, RemoteState, RemoteStatus};

const TRANSPORT_NS: &str = "urn:schemas-upnp-org:service:AVTransport:1";
const RENDERING_NS: &str = "urn:schemas-upnp-org:service:RenderingControl:1";

pub struct DlnaClient {
    http: Client,
    transport_url: String,
    rendering_url: Option<String>,
    local_ip: Option<IpAddr>,
    status_tx: watch::Sender<RemoteStatus>,
    status_rx: watch::Receiver<RemoteStatus>,
    loaded: Arc<AtomicBool>,
    poller: Option<JoinHandle<()>>,
}

impl DlnaClient {
    pub fn new(http: Client, transport_url: String, rendering_url: Option<String>) -> Self {
        let local_ip = local_ip_for_url(&transport_url);
        let (status_tx, status_rx) = watch::channel(RemoteStatus::default());
        let loaded = Arc::new(AtomicBool::new(false));
        let poll_http = http.clone();
        let poll_transport = transport_url.clone();
        let poll_rendering = rendering_url.clone();
        let poll_tx = status_tx.clone();
        let poll_loaded = Arc::clone(&loaded);

        let poller = tokio::spawn(async move {
            let mut played = false;
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                if !poll_loaded.load(Ordering::Relaxed) {
                    played = false;
                    continue;
                }
                let Ok(info) = soap_call(&poll_http, &poll_transport, TRANSPORT_NS, "GetTransportInfo", "<InstanceID>0</InstanceID>").await else {
                    continue;
                };
                let Ok(pos) = soap_call(&poll_http, &poll_transport, TRANSPORT_NS, "GetPositionInfo", "<InstanceID>0</InstanceID>").await else {
                    continue;
                };
                let tstate = xml_tag(&info, "CurrentTransportState").unwrap_or_default();
                let rel_ms = xml_tag(&pos, "RelTime").and_then(|s| parse_clock(&s));
                let state = match tstate.as_str() {
                    "PLAYING" => {
                        played = true;
                        RemoteState::Playing
                    }
                    "PAUSED_PLAYBACK" | "PAUSED_RECORDING" => RemoteState::Paused,
                    "TRANSITIONING" => RemoteState::Buffering,
                    "STOPPED" | "NO_MEDIA_PRESENT" => {
                        if played {
                            RemoteState::Finished
                        } else {
                            RemoteState::Buffering
                        }
                    }
                    _ => poll_tx.borrow().state,
                };
                let volume = if let Some(ref rurl) = poll_rendering {
                    soap_call(
                        &poll_http,
                        rurl,
                        RENDERING_NS,
                        "GetVolume",
                        "<InstanceID>0</InstanceID><Channel>Master</Channel>",
                    )
                    .await
                    .ok()
                    .and_then(|x| xml_tag(&x, "CurrentVolume"))
                    .and_then(|v| v.parse::<f32>().ok())
                    .map(|v| (v / 100.0).clamp(0.0, 1.0))
                    .unwrap_or_else(|| poll_tx.borrow().volume)
                } else {
                    poll_tx.borrow().volume
                };
                let prev = poll_tx.borrow().clone();
                let _ = poll_tx.send(RemoteStatus {
                    state,
                    position_ms: rel_ms.unwrap_or(prev.position_ms),
                    volume,
                    media_id: prev.media_id,
                });
            }
        });

        Self {
            http,
            transport_url,
            rendering_url,
            local_ip,
            status_tx,
            status_rx,
            loaded,
            poller: Some(poller),
        }
    }

    pub fn local_ip(&self) -> Option<IpAddr> {
        self.local_ip
    }

    pub fn status(&self) -> watch::Receiver<RemoteStatus> {
        self.status_rx.clone()
    }

    pub async fn load(&self, media: &CastMedia, position_ms: i64, play: bool) -> Result<(), CastError> {
        let prev_vol = self.status_tx.borrow().volume;
        let _ = self.status_tx.send(RemoteStatus {
            state: RemoteState::Loading,
            position_ms,
            volume: prev_vol,
            media_id: Some(media.id.clone()),
        });
        let _ = soap_call(&self.http, &self.transport_url, TRANSPORT_NS, "Stop", "<InstanceID>0</InstanceID>").await;
        let args = format!(
            "<InstanceID>0</InstanceID><CurrentURI>{}</CurrentURI><CurrentURIMetaData>{}</CurrentURIMetaData>",
            xml_escape(&media.url),
            xml_escape(&build_didl(media))
        );
        soap_call(&self.http, &self.transport_url, TRANSPORT_NS, "SetAVTransportURI", &args).await?;
        soap_call(
            &self.http,
            &self.transport_url,
            TRANSPORT_NS,
            "Play",
            "<InstanceID>0</InstanceID><Speed>1</Speed>",
        )
        .await?;
        if position_ms > 3_000 {
            tokio::time::sleep(Duration::from_millis(1_200)).await;
            let _ = self.seek(position_ms).await;
        }
        if !play {
            let _ = self.pause().await;
        }
        self.loaded.store(true, Ordering::Relaxed);
        Ok(())
    }

    pub async fn play(&self) -> Result<(), CastError> {
        soap_call(
            &self.http,
            &self.transport_url,
            TRANSPORT_NS,
            "Play",
            "<InstanceID>0</InstanceID><Speed>1</Speed>",
        )
        .await?;
        Ok(())
    }

    pub async fn pause(&self) -> Result<(), CastError> {
        soap_call(
            &self.http,
            &self.transport_url,
            TRANSPORT_NS,
            "Pause",
            "<InstanceID>0</InstanceID>",
        )
        .await?;
        Ok(())
    }

    pub async fn seek(&self, position_ms: i64) -> Result<(), CastError> {
        let args = format!(
            "<InstanceID>0</InstanceID><Unit>REL_TIME</Unit><Target>{}</Target>",
            format_clock(position_ms)
        );
        soap_call(&self.http, &self.transport_url, TRANSPORT_NS, "Seek", &args).await?;
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), CastError> {
        self.loaded.store(false, Ordering::Relaxed);
        soap_call(
            &self.http,
            &self.transport_url,
            TRANSPORT_NS,
            "Stop",
            "<InstanceID>0</InstanceID>",
        )
        .await?;
        Ok(())
    }

    pub async fn set_volume(&self, level: f32) -> Result<(), CastError> {
        let Some(ref url) = self.rendering_url else {
            return Ok(());
        };
        let clamped = level.clamp(0.0, 1.0);
        let pct = (clamped * 100.0).round() as u32;
        let args = format!(
            "<InstanceID>0</InstanceID><Channel>Master</Channel><DesiredVolume>{pct}</DesiredVolume>"
        );
        soap_call(&self.http, url, RENDERING_NS, "SetVolume", &args).await?;
        let mut st = self.status_tx.borrow().clone();
        st.volume = clamped;
        let _ = self.status_tx.send(st);
        Ok(())
    }

    pub async fn close(mut self) {
        if let Some(h) = self.poller.take() {
            h.abort();
        }
        let _ = self.stop().await;
    }
}

async fn soap_call(
    http: &Client,
    url: &str,
    service: &str,
    action: &str,
    args: &str,
) -> Result<String, CastError> {
    let body = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:{action} xmlns:u="{service}">{args}</u:{action}></s:Body></s:Envelope>"#
    );
    let resp = http
        .post(url)
        .timeout(Duration::from_secs(6))
        .header("SOAPACTION", format!("\"{service}#{action}\""))
        .header("Content-Type", "text/xml; charset=\"utf-8\"")
        .body(body)
        .send()
        .await?;
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() {
        return Err(CastError::Protocol(format!("DLNA {action}: HTTP {}", status.as_u16())));
    }
    Ok(text)
}

fn local_ip_for_url(url_str: &str) -> Option<IpAddr> {
    let url = Url::parse(url_str).ok()?;
    let host = url.host_str()?;
    let port = url.port_or_known_default().unwrap_or(80);
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect((host, port)).ok()?;
    sock.local_addr().ok().map(|a| a.ip())
}

pub fn format_clock(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

pub fn parse_clock(text: &str) -> Option<i64> {
    let core = text.split('.').next()?.trim();
    let parts: Vec<i64> = core.split(':').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    if parts.len() != 3 {
        return None;
    }
    Some(((parts[0] * 60 + parts[1]) * 60 + parts[2]) * 1000)
}

pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn xml_tag(xml: &str, local_name: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    doc.descendants()
        .find(|n| n.tag_name().name() == local_name)
        .and_then(|n| n.text())
        .map(|s| s.trim().to_string())
}

pub fn build_didl(media: &CastMedia) -> String {
    let info = format!(
        "http-get:*:{}:DLNA.ORG_OP=01;DLNA.ORG_FLAGS=01700000000000000000000000000000",
        media.content_type
    );
    let dur = if media.duration_ms > 0 {
        format!(" duration=\"{}.000\"", format_clock(media.duration_ms))
    } else {
        String::new()
    };
    let album = media
        .album
        .as_deref()
        .map(|a| format!("<upnp:album>{}</upnp:album>", xml_escape(a)))
        .unwrap_or_default();
    let art = media
        .image_url
        .as_deref()
        .map(|u| format!("<upnp:albumArtURI>{}</upnp:albumArtURI>", xml_escape(u)))
        .unwrap_or_default();
    format!(
        r#"<DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/"><item id="0" parentID="-1" restricted="1"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><upnp:artist>{}</upnp:artist>{album}{art}<upnp:class>object.item.audioItem.musicTrack</upnp:class><res protocolInfo="{}"{dur}>{}</res></item></DIDL-Lite>"#,
        xml_escape(&media.title),
        xml_escape(&media.artist),
        xml_escape(&media.artist),
        xml_escape(&info),
        xml_escape(&media.url)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_roundtrips() {
        assert_eq!(format_clock(205_000), "0:03:25");
        assert_eq!(parse_clock("0:03:25.500"), Some(205_000));
    }

    #[test]
    fn didl_escapes_xml() {
        let m = CastMedia {
            id: "v1".into(),
            url: "http://10.0.0.2:9000/s/a.m4a".into(),
            content_type: "audio/mp4".into(),
            title: "Tom & Jerry".into(),
            artist: "A <B>".into(),
            album: None,
            image_url: None,
            duration_ms: 120_000,
            live: false,
        };
        let xml = build_didl(&m);
        assert!(xml.contains("Tom &amp; Jerry"));
        assert!(xml.contains("A &lt;B&gt;"));
        assert!(xml.contains("duration=\"0:02:00.000\""));
    }
}
