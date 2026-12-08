mod library;

pub use library::{LibraryPage, LibrarySection, ResourceKind};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, StatusCode, redirect::Policy};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::time::Duration;
use url::Url;

const TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
const SCOPES: &str =
    "user-read-private user-library-read playlist-read-private playlist-read-collaborative";

pub struct Authorization {
    pub url: Url,
    pub verifier: String,
    pub state: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Callback {
    Code(String),
    Denied,
}

fn random_token() -> Result<String, Error> {
    let mut bytes = [0; 32];
    getrandom::getrandom(&mut bytes).map_err(|_| Error::Random)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub fn authorization(client_id: &str, redirect_uri: &str) -> Result<Authorization, Error> {
    let verifier = random_token()?;
    let state = random_token()?;
    let mut url =
        Url::parse("https://accounts.spotify.com/authorize").expect("Spotify authorize URL");
    url.query_pairs_mut().extend_pairs([
        ("client_id", client_id),
        ("response_type", "code"),
        ("redirect_uri", redirect_uri),
        ("code_challenge_method", "S256"),
        ("code_challenge", &pkce_challenge(&verifier)),
        ("state", &state),
        ("scope", SCOPES),
    ]);
    Ok(Authorization {
        url,
        verifier,
        state,
    })
}

pub fn parse_callback(url: &Url, expected_state: &str) -> Option<Callback> {
    let (mut state, mut code, mut error) = (None, None, None);
    for (key, value) in url.query_pairs() {
        let field = match key.as_ref() {
            "state" => &mut state,
            "code" => &mut code,
            "error" => &mut error,
            _ => continue,
        };
        if value.is_empty() || field.replace(value).is_some() {
            return None;
        }
    }
    if state.as_deref() != Some(expected_state) {
        return None;
    }
    match (code, error) {
        (Some(code), None) => Some(Callback::Code(code.into_owned())),
        (None, Some(_)) => Some(Callback::Denied),
        _ => None,
    }
}

#[derive(Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: u64,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Profile {
    pub display_name: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Could not start secure Spotify sign-in.")]
    Random,
    #[error("Could not reach Spotify. Check your connection and try again.")]
    Network,
    #[error("Spotify returned an unreadable response.")]
    Response,
    #[error("Reconnect Spotify to continue.")]
    Unauthorized,
    #[error(
        "Spotify did not grant this account access. Check the app’s Spotify access and try again."
    )]
    Forbidden,
    #[error("This item is unavailable through Spotify. Open it in Spotify to view it.")]
    NotFound,
    #[error("Spotify is limiting requests. Try again in a moment.")]
    RateLimited,
    #[error("Spotify could not complete the request. Try again.")]
    Service,
    #[error("This Spotify item is invalid.")]
    InvalidItem,
}

#[derive(Clone)]
pub struct SpotifyClient(Client);

impl SpotifyClient {
    pub fn new() -> Result<Self, Error> {
        Client::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(15))
            .build()
            .map(Self)
            .map_err(|_| Error::Network)
    }

    pub async fn exchange(
        &self,
        client_id: &str,
        redirect: &str,
        verifier: &str,
        code: &str,
    ) -> Result<Tokens, Error> {
        self.tokens(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("redirect_uri", redirect),
            ("code_verifier", verifier),
            ("code", code),
        ])
        .await
    }

    pub async fn refresh(&self, client_id: &str, token: &str) -> Result<Tokens, Error> {
        self.tokens(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", token),
        ])
        .await
    }

    async fn tokens(&self, form: &[(&str, &str)]) -> Result<Tokens, Error> {
        let response = self
            .0
            .post(TOKEN_URL)
            .form(form)
            .send()
            .await
            .map_err(|_| Error::Network)?;
        if response.status() == StatusCode::BAD_REQUEST {
            #[derive(Deserialize)]
            struct TokenError {
                error: String,
            }
            if response
                .json::<TokenError>()
                .await
                .is_ok_and(|body| body.error == "invalid_grant")
            {
                return Err(Error::Unauthorized);
            }
            return Err(Error::Service);
        }
        decode(response).await
    }

    pub async fn profile(&self, token: &str) -> Result<Profile, Error> {
        self.get("me", token, &[]).await
    }

    pub async fn page(
        &self,
        section: LibrarySection,
        id: Option<&str>,
        offset: u32,
        token: &str,
    ) -> Result<LibraryPage, Error> {
        let path = section.path(id)?;
        let mut query = vec![("limit", "50".to_string()), ("offset", offset.to_string())];
        if section == LibrarySection::PlaylistTracks {
            query.push(("additional_types", "track,episode".to_string()));
        }
        let result = self.get(&path, token, &query).await;
        let value = match result {
            Err(Error::NotFound) if section == LibrarySection::PlaylistTracks => {
                self.get(
                    &format!("{}/tracks", path.trim_end_matches("/items")),
                    token,
                    &query,
                )
                .await?
            }
            other => other?,
        };
        section.parse_page(value, id, offset)
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        token: &str,
        query: &[(&str, String)],
    ) -> Result<T, Error> {
        let response = self
            .0
            .get(format!("https://api.spotify.com/v1/{path}"))
            .bearer_auth(token)
            .query(query)
            .send()
            .await
            .map_err(|_| Error::Network)?;
        decode(response).await
    }
}

async fn decode<T: DeserializeOwned>(response: reqwest::Response) -> Result<T, Error> {
    match response.status() {
        status if status.is_success() => response.json().await.map_err(|_| Error::Response),
        StatusCode::UNAUTHORIZED => Err(Error::Unauthorized),
        StatusCode::FORBIDDEN => Err(Error::Forbidden),
        StatusCode::NOT_FOUND => Err(Error::NotFound),
        StatusCode::TOO_MANY_REQUESTS => Err(Error::RateLimited),
        _ => Err(Error::Service),
    }
}
