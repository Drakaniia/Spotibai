//! LAN discovery for Chromecast (`_googlecast._tcp.local` over mDNS) and DLNA renderers
//! (`urn:schemas-upnp-org:device:MediaRenderer:1` over SSDP + UPnP XML description).

use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

use reqwest::Client;
use tokio::net::UdpSocket;
use tokio::time::timeout;
use url::Url;

use super::{CastKind, CastTarget};

const MDNS_ADDR: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 251), 5353);
const SSDP_ADDR: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900);
const GOOGLECAST_SERVICE: &str = "_googlecast._tcp.local";

/// Scans the local network for Chromecast and DLNA audio renderers for up to `duration`.
pub async fn discover(http: &Client, duration: Duration) -> Vec<CastTarget> {
    let (casts, dlnas) = tokio::join!(discover_chromecasts(duration), discover_dlna(http, duration));
    let mut out = Vec::with_capacity(casts.len() + dlnas.len());
    let mut seen = HashSet::new();
    for target in casts.into_iter().chain(dlnas) {
        if seen.insert(target.id.clone()) {
            out.push(target);
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

async fn discover_chromecasts(duration: Duration) -> Vec<CastTarget> {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await else {
        return Vec::new();
    };
    let query = build_mdns_ptr_query(GOOGLECAST_SERVICE);
    let _ = sock.send_to(&query, SocketAddr::V4(MDNS_ADDR)).await;

    let mut srv: HashMap<String, (String, u16)> = HashMap::new();
    let mut txt: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut addrs: HashMap<String, Ipv4Addr> = HashMap::new();
    let mut instances: HashSet<String> = HashSet::new();

    let deadline = Instant::now() + duration;
    let mut buf = vec![0u8; 4096];
    let mut resent = false;
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if !resent && remaining <= duration / 2 {
            let _ = sock.send_to(&query, SocketAddr::V4(MDNS_ADDR)).await;
            resent = true;
        }
        let step = remaining.min(Duration::from_millis(350));
        match timeout(step, sock.recv_from(&mut buf)).await {
            Ok(Ok((n, src))) => {
                parse_mdns_packet(&buf[..n], src, &mut instances, &mut srv, &mut txt, &mut addrs);
            }
            _ => continue,
        }
    }

    let mut targets = Vec::new();
    for inst in instances {
        let Some((target_host, port)) = srv.get(&inst) else {
            continue;
        };
        let ip = addrs
            .get(&target_host.to_lowercase())
            .map(|ip| ip.to_string())
            .unwrap_or_else(|| target_host.clone());
        let props = txt.get(&inst);
        let id = props
            .and_then(|p| p.get("id"))
            .cloned()
            .unwrap_or_else(|| format!("cast:{ip}:{port}"));
        let name = props
            .and_then(|p| p.get("fn"))
            .cloned()
            .unwrap_or_else(|| inst.split('.').next().unwrap_or("Chromecast").to_string());
        let model = props.and_then(|p| p.get("md")).cloned();
        targets.push(CastTarget {
            id,
            name,
            kind: CastKind::Chromecast,
            host: ip,
            port: *port,
            model,
            transport_url: None,
            rendering_url: None,
        });
    }
    targets
}

async fn discover_dlna(http: &Client, duration: Duration) -> Vec<CastTarget> {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await else {
        return Vec::new();
    };
    let req = concat!(
        "M-SEARCH * HTTP/1.1\r\n",
        "HOST: 239.255.255.250:1900\r\n",
        "MAN: \"ssdp:discover\"\r\n",
        "MX: 2\r\n",
        "ST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n"
    );
    let _ = sock.send_to(req.as_bytes(), SocketAddr::V4(SSDP_ADDR)).await;

    let mut locations = HashSet::new();
    let deadline = Instant::now() + duration;
    let mut buf = vec![0u8; 4096];
    let mut resent = false;
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if !resent && remaining <= duration / 2 {
            let _ = sock.send_to(req.as_bytes(), SocketAddr::V4(SSDP_ADDR)).await;
            resent = true;
        }
        let step = remaining.min(Duration::from_millis(350));
        match timeout(step, sock.recv_from(&mut buf)).await {
            Ok(Ok((n, _))) => {
                if let Ok(text) = std::str::from_utf8(&buf[..n]) {
                    if let Some(loc) = ssdp_location(text) {
                        locations.insert(loc);
                    }
                }
            }
            _ => continue,
        }
    }

    let mut targets = Vec::new();
    for loc in locations {
        let Ok(resp) = http.get(&loc).timeout(Duration::from_secs(3)).send().await else {
            continue;
        };
        let Ok(xml) = resp.text().await else {
            continue;
        };
        if let Some(target) = parse_dlna_description(&xml, &loc) {
            targets.push(target);
        }
    }
    targets
}

pub fn ssdp_location(reply: &str) -> Option<String> {
    reply.lines().find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case("LOCATION")
            .then(|| v.trim().to_string())
            .filter(|s| !s.is_empty())
    })
}

pub fn parse_dlna_description(xml: &str, location: &str) -> Option<CastTarget> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let friendly = doc
        .descendants()
        .find(|n| n.has_tag_name("friendlyName"))
        .and_then(|n| n.text())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let base_str = doc
        .descendants()
        .find(|n| n.has_tag_name("URLBase"))
        .and_then(|n| n.text())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(location);
    let base = Url::parse(base_str).ok()?;
    let model = doc
        .descendants()
        .find(|n| n.has_tag_name("modelName"))
        .and_then(|n| n.text())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let id = doc
        .descendants()
        .find(|n| n.has_tag_name("UDN"))
        .and_then(|n| n.text())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(location)
        .to_string();

    let mut transport_url = None;
    let mut rendering_url = None;
    for svc in doc.descendants().filter(|n| n.has_tag_name("service")) {
        let stype = svc
            .children()
            .find(|n| n.has_tag_name("serviceType"))
            .and_then(|n| n.text())
            .unwrap_or("");
        let Some(ctrl) = svc
            .children()
            .find(|n| n.has_tag_name("controlURL"))
            .and_then(|n| n.text())
            .map(str::trim)
        else {
            continue;
        };
        let Ok(resolved) = base.join(ctrl) else {
            continue;
        };
        if stype.contains("AVTransport") && transport_url.is_none() {
            transport_url = Some(resolved.to_string());
        } else if stype.contains("RenderingControl") && rendering_url.is_none() {
            rendering_url = Some(resolved.to_string());
        }
    }

    let transport = transport_url?;
    let host = base.host_str().unwrap_or("").to_string();
    let port = base.port_or_known_default().unwrap_or(80);
    Some(CastTarget {
        id,
        name: friendly,
        kind: CastKind::Dlna,
        host,
        port,
        model,
        transport_url: Some(transport),
        rendering_url,
    })
}

/// Builds a standard mDNS PTR query packet (unicast-response bit set so non-5353 sockets get replies).
pub fn build_mdns_ptr_query(service: &str) -> Vec<u8> {
    let mut out = vec![
        0x00, 0x00, // ID
        0x00, 0x00, // Flags
        0x00, 0x01, // QDCOUNT = 1
        0x00, 0x00, // ANCOUNT
        0x00, 0x00, // NSCOUNT
        0x00, 0x00, // ARCOUNT
    ];
    for label in service.split('.') {
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.push(0x00);
    out.extend_from_slice(&12u16.to_be_bytes()); // QTYPE = PTR
    out.extend_from_slice(&0x8001u16.to_be_bytes()); // QCLASS = IN | QU (unicast reply)
    out
}

fn parse_mdns_packet(
    pkt: &[u8],
    src: SocketAddr,
    instances: &mut HashSet<String>,
    srv: &mut HashMap<String, (String, u16)>,
    txt: &mut HashMap<String, HashMap<String, String>>,
    addrs: &mut HashMap<String, Ipv4Addr>,
) {
    if pkt.len() < 12 {
        return;
    }
    let qd = u16::from_be_bytes([pkt[4], pkt[5]]) as usize;
    let an = u16::from_be_bytes([pkt[6], pkt[7]]) as usize;
    let ns = u16::from_be_bytes([pkt[8], pkt[9]]) as usize;
    let ar = u16::from_be_bytes([pkt[10], pkt[11]]) as usize;
    let mut pos = 12usize;

    for _ in 0..qd {
        if read_dns_name(pkt, &mut pos).is_none() || pos + 4 > pkt.len() {
            return;
        }
        pos += 4;
    }

    for _ in 0..(an + ns + ar) {
        let Some(name) = read_dns_name(pkt, &mut pos) else {
            return;
        };
        if pos + 10 > pkt.len() {
            return;
        }
        let rtype = u16::from_be_bytes([pkt[pos], pkt[pos + 1]]);
        let rdlen = u16::from_be_bytes([pkt[pos + 8], pkt[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlen > pkt.len() {
            return;
        }
        let rdata_start = pos;
        let rdata = &pkt[pos..pos + rdlen];
        pos += rdlen;

        match rtype {
            12 => {
                // PTR
                let mut rpos = rdata_start;
                if let Some(target) = read_dns_name(pkt, &mut rpos) {
                    if name.eq_ignore_ascii_case(GOOGLECAST_SERVICE) {
                        instances.insert(target);
                    }
                }
            }
            33 if rdlen >= 6 => {
                // SRV
                let port = u16::from_be_bytes([rdata[4], rdata[5]]);
                let mut rpos = rdata_start + 6;
                if let Some(host) = read_dns_name(pkt, &mut rpos) {
                    if name.to_lowercase().ends_with(GOOGLECAST_SERVICE) {
                        instances.insert(name.clone());
                    }
                    if let SocketAddr::V4(v4) = src {
                        addrs.entry(host.to_lowercase()).or_insert(*v4.ip());
                    }
                    srv.insert(name, (host, port));
                }
            }
            16 => {
                // TXT
                let mut map = HashMap::new();
                let mut i = 0;
                while i < rdata.len() {
                    let len = rdata[i] as usize;
                    i += 1;
                    if i + len > rdata.len() {
                        break;
                    }
                    if let Ok(entry) = std::str::from_utf8(&rdata[i..i + len]) {
                        if let Some((k, v)) = entry.split_once('=') {
                            map.insert(k.to_string(), v.to_string());
                        }
                    }
                    i += len;
                }
                if !map.is_empty() {
                    txt.entry(name).or_default().extend(map);
                }
            }
            1 if rdlen == 4 => {
                // A
                addrs.insert(
                    name.to_lowercase(),
                    Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3]),
                );
            }
            _ => {}
        }
    }
}

fn read_dns_name(pkt: &[u8], pos: &mut usize) -> Option<String> {
    let mut labels = Vec::new();
    let mut cur = *pos;
    let mut jumped = false;
    let mut hops = 0;
    loop {
        if cur >= pkt.len() || hops > 32 {
            return None;
        }
        let len = pkt[cur];
        if len == 0 {
            if !jumped {
                *pos = cur + 1;
            }
            break;
        }
        if len & 0xC0 == 0xC0 {
            if cur + 1 >= pkt.len() {
                return None;
            }
            let ptr = (((len & 0x3F) as usize) << 8) | (pkt[cur + 1] as usize);
            if !jumped {
                *pos = cur + 2;
                jumped = true;
            }
            cur = ptr;
            hops += 1;
            continue;
        }
        let start = cur + 1;
        let end = start + (len as usize);
        if end > pkt.len() {
            return None;
        }
        labels.push(std::str::from_utf8(&pkt[start..end]).ok()?.to_string());
        cur = end;
    }
    Some(labels.join("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ssdp_location_and_upnp_description() {
        let reply = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLOCATION: http://192.168.1.50:49152/desc.xml\r\n\r\n";
        let loc = ssdp_location(reply).unwrap();
        assert_eq!(loc, "http://192.168.1.50:49152/desc.xml");

        let xml = r#"<?xml version="1.0"?>
        <root xmlns="urn:schemas-upnp-org:device-1-0">
          <device>
            <friendlyName>Living Room TV</friendlyName>
            <modelName>Bravia</modelName>
            <UDN>uuid:abc-123</UDN>
            <serviceList>
              <service>
                <serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType>
                <controlURL>/upnp/control/AVTransport1</controlURL>
              </service>
              <service>
                <serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType>
                <controlURL>/upnp/control/RenderingControl1</controlURL>
              </service>
            </serviceList>
          </device>
        </root>"#;
        let target = parse_dlna_description(xml, &loc).unwrap();
        assert_eq!(target.name, "Living Room TV");
        assert_eq!(target.kind, CastKind::Dlna);
        assert_eq!(
            target.transport_url.as_deref(),
            Some("http://192.168.1.50:49152/upnp/control/AVTransport1")
        );
        assert_eq!(
            target.rendering_url.as_deref(),
            Some("http://192.168.1.50:49152/upnp/control/RenderingControl1")
        );
    }

    #[test]
    fn builds_valid_mdns_ptr_query() {
        let q = build_mdns_ptr_query(GOOGLECAST_SERVICE);
        assert_eq!(&q[4..6], &[0, 1]);
        assert_eq!(&q[q.len() - 4..], &[0x00, 0x0c, 0x80, 0x01]);
    }
}
