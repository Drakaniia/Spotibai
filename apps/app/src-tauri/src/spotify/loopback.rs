use std::time::Duration;

use spotibai_core::spotify::{Callback, parse_callback};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use url::Url;

const PATH: &str = "/spotify/callback";
const MAX_REQUEST_BYTES: usize = 16 * 1024;

pub(super) async fn bind() -> Result<(TcpListener, String), String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|_| "Could not start the Spotify sign-in callback.")?;
    let port = listener
        .local_addr()
        .map_err(|_| "Could not read the Spotify callback port.")?
        .port();
    Ok((listener, format!("http://127.0.0.1:{port}{PATH}")))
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
            let Ok(Some(query)) = timeout(Duration::from_secs(2), read_query(&mut stream)).await else {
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

async fn read_query(stream: &mut TcpStream) -> Option<String> {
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
    (path == PATH).then(|| query.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_wrong_state_without_consuming_the_listener() {
        let (listener, redirect) = bind().await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move { receive(listener, &redirect, "expected").await });

        for (state, expected_status) in [("wrong", "400 Bad Request"), ("expected", "200 OK")] {
            let mut stream = TcpStream::connect(address).await.unwrap();
            let request = format!(
                "GET {PATH}?code=one-time&state={state} HTTP/1.1\r\nHost: {address}\r\n\r\n"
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
