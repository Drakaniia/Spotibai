use std::time::Duration;

use spotibai_core::spotify::{Callback, parse_callback};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use url::Url;

pub(super) fn default_redirect() -> &'static str {
    option_env!("SPOTIBAI_SPOTIFY_DESKTOP_REDIRECT_URI")
        .unwrap_or("http://127.0.0.1:8888/spotify/callback")
}

fn configured_redirect(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|_| "Invalid Spotify desktop redirect URI.")?;
    if url.scheme() != "http"
        || url.host_str() != Some("127.0.0.1")
        || url.port().is_none_or(|port| port == 0)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("Use a loopback Spotify redirect with an explicit port and path.".into());
    }
    Ok(url)
}
const MAX_REQUEST_BYTES: usize = 16 * 1024;

pub(super) async fn bind(custom: Option<&str>) -> Result<(TcpListener, String), String> {
    let mut redirect = configured_redirect(custom.unwrap_or_else(|| default_redirect()))?;
    let address = ("127.0.0.1", redirect.port().unwrap());
    let listener = match TcpListener::bind(address).await {
        Ok(listener) => listener,
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
            TcpListener::bind(("127.0.0.1", 0))
                .await
                .map_err(|_| "Could not bind Spotify callback.")?
        }
        Err(_) => return Err("Could not start the Spotify sign-in callback.".into()),
    };
    let port = listener
        .local_addr()
        .map_err(|_| "Could not read Spotify callback port.")?
        .port();
    redirect
        .set_port(Some(port))
        .map_err(|_| "Invalid Spotify callback port.")?;
    Ok((listener, redirect.to_string()))
}

pub(super) async fn receive(
    listener: TcpListener,
    redirect: &str,
    state: &str,
) -> Option<Callback> {
    timeout(Duration::from_secs(super::LOGIN_SECONDS), async {
        let mut url = Url::parse(redirect).ok()?;
        loop {
            let (mut stream, _) = listener.accept().await.ok()?;
            let Ok(Some(query)) = timeout(Duration::from_secs(2), read_query(&mut stream, url.path())).await else {
                continue;
            };
            url.set_query(Some(&query));
            let callback = parse_callback(&url, state);
            let (status, body) = match &callback {
                Some(Callback::Code(_)) => ("200 OK", "Return to Spotibai to finish connecting Spotify."),
                Some(Callback::Denied) => ("200 OK", "Spotify sign-in was declined. You can return to Spotibai."),
                None => ("400 Bad Request", "This Spotify sign-in callback is invalid. Return to Spotibai."),
            };
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len(),
            );
            let _ = timeout(Duration::from_secs(2), stream.write_all(response.as_bytes())).await;
            if callback.is_some() {
                return callback;
            }
        }
    }).await.ok().flatten()
}

async fn read_query(stream: &mut TcpStream, expected_path: &str) -> Option<String> {
    let mut request = Vec::new();
    let mut chunk = [0; 1024];
    loop {
        let count = stream.read(&mut chunk).await.ok()?;
        if count == 0 || request.len() + count > MAX_REQUEST_BYTES {
            return None;
        }
        request.extend_from_slice(&chunk[..count]);
        if request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
            break;
        }
    }
    let line_end = request.iter().position(|byte| *byte == b'\r')?;
    let mut parts = std::str::from_utf8(&request[..line_end])
        .ok()?
        .split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let (path, query) = parts.next()?.split_once('?')?;
    (path == expected_path).then(|| query.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_explicit_ipv4_loopback_port() {
        assert_eq!(
            configured_redirect("http://127.0.0.1:8888/spotify/callback")
                .unwrap()
                .path(),
            "/spotify/callback"
        );
        for value in [
            "http://127.0.0.1/callback",
            "http://example.com:8888/callback",
            "http://127.0.0.1:8888/callback?state=x",
        ] {
            assert!(configured_redirect(value).is_err());
        }
    }

    #[tokio::test]
    async fn rejects_wrong_state_without_consuming_the_listener() {
        let (listener, redirect) = bind(Some("http://127.0.0.1:8888/callback")).await.unwrap();
        let address = listener.local_addr().unwrap();
        let path = Url::parse(&redirect).unwrap().path().to_string();
        let task = tokio::spawn(async move { receive(listener, &redirect, "expected").await });

        for (state, expected_status) in [("wrong", "400 Bad Request"), ("expected", "200 OK")] {
            let mut stream = TcpStream::connect(address).await.unwrap();
            let request = format!(
                "GET {path}?code=one-time&state={state} HTTP/1.1\r\nHost: {address}\r\n\r\n"
            );
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).await.unwrap();
            assert!(response.starts_with(&format!("HTTP/1.1 {expected_status}")));
            assert!(!response.contains("one-time"));
        }

        assert_eq!(task.await.unwrap(), Some(Callback::Code("one-time".into())));
    }
}
