use super::{Error, SpotifyClient, decode};
use reqwest::{Method, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Request {
    Search { query: String },
    Playlists,
    Liked,
    Albums,
    Recent,
    Playlist { id: String },
    Album { id: String },
    Create { name: String },
    Rename { id: String, name: String },
    Add { id: String, track: String },
    Remove { id: String, track: String },
    Save { track: String, saved: bool },
    Devices,
    Queue,
    State,
    Transfer { device: String },
    Play { device: String, uri: String },
    Pause { device: String },
    Resume { device: String },
    Next { device: String },
    Previous { device: String },
    Enqueue { device: String, track: String },
}

fn id(value: &str) -> Result<&str, Error> {
    if value.is_empty() || value.len() > 128 || !value.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(Error::InvalidItem);
    }
    Ok(value)
}

impl SpotifyClient {
    pub async fn request(
        &self,
        token: &str,
        request: &Request,
        offset: u32,
    ) -> Result<Value, Error> {
        use Method as M;
        use Request::*;
        let build = |method, path: &str| {
            self.0
                .request(method, format!("https://api.spotify.com/v1/{path}"))
                .bearer_auth(token)
        };
        let page = |path: &str| build(M::GET, path).query(&[("limit", 30), ("offset", offset)]);
        let control =
            |method, path: &str, device: &str| build(method, path).query(&[("device_id", device)]);
        let track_uri =
            |track: &str| -> Result<String, Error> { Ok(format!("spotify:track:{}", id(track)?)) };
        let req = match request {
            Search { query } => build(M::GET, "search").query(&[
                ("q", query.as_str()),
                ("type", "track,album,playlist,artist"),
                ("limit", "10"),
            ]),
            Playlists => page("me/playlists"),
            Liked => page("me/tracks"),
            Albums => page("me/albums"),
            Recent => build(M::GET, "me/player/recently-played"),
            Playlist { id: key } => page(&format!("playlists/{}/items", id(key)?)),
            Album { id: key } => page(&format!("albums/{}/tracks", id(key)?)),
            Create { name } => {
                build(M::POST, "me/playlists").json(&json!({"name":name,"public":false}))
            }
            Rename { id: key, name } => {
                build(M::PUT, &format!("playlists/{}", id(key)?)).json(&json!({"name":name}))
            }
            Add { id: key, track } => build(M::POST, &format!("playlists/{}/items", id(key)?))
                .json(&json!({"uris":[track_uri(track)?]})),
            Remove { id: key, track } => build(M::DELETE, &format!("playlists/{}/items", id(key)?))
                .json(&json!({"items":[{"uri":track_uri(track)?}]})),
            Save { track, saved } => build(if *saved { M::PUT } else { M::DELETE }, "me/library")
                .query(&[("uris", track_uri(track)?)]),
            Devices => build(M::GET, "me/player/devices"),
            Queue => build(M::GET, "me/player/queue"),
            State => build(M::GET, "me/player"),
            Transfer { device } => build(M::PUT, "me/player").json(&json!({"device_ids":[device]})),
            Play { device, uri } => {
                let body = if uri.starts_with("spotify:track:") {
                    json!({"uris":[uri]})
                } else if uri.starts_with("spotify:playlist:") || uri.starts_with("spotify:album:")
                {
                    json!({"context_uri":uri})
                } else {
                    return Err(Error::InvalidItem);
                };
                control(M::PUT, "me/player/play", device).json(&body)
            }
            Pause { device } => control(M::PUT, "me/player/pause", device),
            Resume { device } => control(M::PUT, "me/player/play", device),
            Next { device } => control(M::POST, "me/player/next", device),
            Previous { device } => control(M::POST, "me/player/previous", device),
            Enqueue { device, track } => {
                control(M::POST, "me/player/queue", device).query(&[("uri", track_uri(track)?)])
            }
        };
        let response = req.send().await.map_err(|_| Error::Network)?;
        if response.status() == StatusCode::NO_CONTENT
            || (response.status().is_success() && response.content_length() == Some(0))
        {
            return Ok(Value::Null);
        }
        decode(response).await
    }
}
