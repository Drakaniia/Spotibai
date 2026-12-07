//! Ephemeral local HTTP range server that bridges local files and header-bearing remote streams
//! to Chromecast and DLNA receivers on the LAN.

use std::collections::{BTreeMap, HashMap};
use std::io::SeekFrom;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use futures_util::StreamExt;
use reqwest::Client;
use tokio::fs::File;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

#[derive(Debug, Clone)]
pub enum CastSource {
    File {
        path: PathBuf,
        content_type: String,
    },
    Web {
        url: String,
        headers: BTreeMap<String, String>,
        content_type: String,
    },
}

impl CastSource {
    fn content_type(&self) -> &str {
        match self {
            Self::File { content_type, .. } | Self::Web { content_type, .. } => content_type,
        }
    }
}

pub struct CastServer {
    port: u16,
    sources: Arc<Mutex<HashMap<String, CastSource>>>,
    order: Arc<Mutex<Vec<String>>>,
    task: JoinHandle<()>,
}

impl CastServer {
    pub async fn start(http: Client) -> std::io::Result<Self> {
        let listener = TcpListener::bind("0.0.0.0:0").await?;
        let port = listener.local_addr()?.port();
        let sources: Arc<Mutex<HashMap<String, CastSource>>> = Arc::new(Mutex::new(HashMap::new()));
        let order: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let srv_sources = Arc::clone(&sources);

        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let map = Arc::clone(&srv_sources);
                let client = http.clone();
                tokio::spawn(async move {
                    let _ = handle_client(stream, map, client).await;
                });
            }
        });

        Ok(Self {
            port,
            sources,
            order,
            task,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn publish(&self, source: CastSource, host: IpAddr) -> String {
        let mut raw = [0u8; 16];
        let _ = getrandom::getrandom(&mut raw);
        let token = hex::encode(raw);
        let ext = match source.content_type() {
            "audio/mp4" => "m4a",
            "audio/webm" => "webm",
            "audio/mpeg" => "mp3",
            "audio/flac" => "flac",
            "audio/ogg" => "ogg",
            _ => "audio",
        };
        {
            let mut map = self.sources.lock().unwrap();
            let mut ord = self.order.lock().unwrap();
            map.insert(token.clone(), source);
            ord.push(token.clone());
            while ord.len() > 8 {
                let old = ord.remove(0);
                map.remove(&old);
            }
        }
        format!("http://{host}:{}/s/{token}.{ext}", self.port)
    }
}

impl Drop for CastServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn handle_client(
    stream: TcpStream,
    sources: Arc<Mutex<HashMap<String, CastSource>>>,
    http: Client,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).await? == 0 {
        return Ok(());
    }
    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).await? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    let mut stream = reader.into_inner();

    let token = path
        .strip_prefix("/s/")
        .unwrap_or("")
        .split(['.', '?'])
        .next()
        .unwrap_or("");
    let source = sources.lock().unwrap().get(token).cloned();
    let Some(source) = source.filter(|_| method == "GET" || method == "HEAD") else {
        stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    };
    let head = method == "HEAD";
    let range = headers.get("range").map(String::as_str);

    match source {
        CastSource::File { path, content_type } => {
            serve_file(&mut stream, path, &content_type, range, head).await
        }
        CastSource::Web {
            url,
            headers: upstream_headers,
            content_type,
        } => serve_web(&mut stream, &http, &url, &upstream_headers, &content_type, range, head).await,
    }
}

async fn serve_file(
    stream: &mut TcpStream,
    path: PathBuf,
    content_type: &str,
    range: Option<&str>,
    head: bool,
) -> std::io::Result<()> {
    let mut file = match File::open(&path).await {
        Ok(f) => f,
        Err(_) => {
            stream
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await?;
            return Ok(());
        }
    };
    let total = file.metadata().await?.len();
    let (start, end, partial) = match range.and_then(|r| parse_byte_range(r, total)) {
        Some((s, e)) => (s, e, true),
        None => (0, total.saturating_sub(1), false),
    };
    let len = if total == 0 { 0 } else { end - start + 1 };
    let status = if partial { "206 Partial Content" } else { "200 OK" };
    let mut resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nAccept-Ranges: bytes\r\nContent-Length: {len}\r\nConnection: close\r\n"
    );
    if partial {
        resp.push_str(&format!("Content-Range: bytes {start}-{end}/{total}\r\n"));
    }
    resp.push_str("\r\n");
    stream.write_all(resp.as_bytes()).await?;
    if head || len == 0 {
        return Ok(());
    }
    file.seek(SeekFrom::Start(start)).await?;
    let mut limited = file.take(len);
    let mut buf = vec![0u8; 32 * 1024];
    loop {
        let n = limited.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        stream.write_all(&buf[..n]).await?;
    }
    Ok(())
}

async fn serve_web(
    stream: &mut TcpStream,
    http: &Client,
    url: &str,
    upstream_headers: &BTreeMap<String, String>,
    content_type: &str,
    range: Option<&str>,
    head: bool,
) -> std::io::Result<()> {
    let mut req = if head { http.head(url) } else { http.get(url) };
    for (k, v) in upstream_headers {
        req = req.header(k.as_str(), v.as_str());
    }
    if let Some(r) = range {
        req = req.header("Range", r);
    }
    let Ok(resp) = req.send().await else {
        stream
            .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    };
    let code = resp.status();
    let ct = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or(content_type);
    let mut out = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {ct}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n",
        code.as_u16(),
        code.canonical_reason().unwrap_or("OK")
    );
    if let Some(cl) = resp.headers().get("content-length").and_then(|v| v.to_str().ok()) {
        out.push_str(&format!("Content-Length: {cl}\r\n"));
    }
    if let Some(cr) = resp.headers().get("content-range").and_then(|v| v.to_str().ok()) {
        out.push_str(&format!("Content-Range: {cr}\r\n"));
    }
    out.push_str("\r\n");
    stream.write_all(out.as_bytes()).await?;
    if head {
        return Ok(());
    }
    let mut body = resp.bytes_stream();
    while let Some(chunk) = body.next().await {
        let Ok(bytes) = chunk else { break };
        if stream.write_all(&bytes).await.is_err() {
            break;
        }
    }
    Ok(())
}

pub fn parse_byte_range(header: &str, total: u64) -> Option<(u64, u64)> {
    let spec = header.strip_prefix("bytes=")?.split(',').next()?.trim();
    let (a, b) = spec.split_once('-')?;
    if total == 0 {
        return None;
    }
    if a.is_empty() {
        let suffix: u64 = b.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total.saturating_sub(suffix);
        return Some((start, total - 1));
    }
    let start: u64 = a.parse().ok()?;
    let end = if b.is_empty() {
        total - 1
    } else {
        b.parse::<u64>().ok()?.min(total - 1)
    };
    (start <= end && start < total).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_byte_ranges() {
        assert_eq!(parse_byte_range("bytes=0-99", 500), Some((0, 99)));
        assert_eq!(parse_byte_range("bytes=100-", 500), Some((100, 499)));
        assert_eq!(parse_byte_range("bytes=-50", 500), Some((450, 499)));
        assert_eq!(parse_byte_range("bytes=600-700", 500), None);
    }

    #[tokio::test]
    async fn serves_local_file_with_range() {
        let dir = std::env::temp_dir().join(format!("spotibai-cast-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("sample.m4a");
        std::fs::write(&file, b"0123456789abcdef").unwrap();

        let http = Client::new();
        let server = CastServer::start(http.clone()).await.unwrap();
        let url = server.publish(
            CastSource::File {
                path: file.clone(),
                content_type: "audio/mp4".into(),
            },
            IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
        );
        let resp = http.get(&url).header("Range", "bytes=4-9").send().await.unwrap();
        assert_eq!(resp.status().as_u16(), 206);
        assert_eq!(resp.bytes().await.unwrap().as_ref(), b"456789");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
