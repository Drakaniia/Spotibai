#[cfg(desktop)]
mod loopback;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use spotibai_core::spotify::{
    self, Callback, Error, LibraryPage, LibrarySection, Profile, ResourceKind, SpotifyClient,
    Tokens,
};
use tauri::{AppHandle, Emitter, Manager, State, async_runtime};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_spotibai_secure_store::SecureStoreExt;
use tokio::sync::Mutex;

const SESSION_KEY: &str = "spotify_player_session_v1";
#[cfg(mobile)]
const PENDING_KEY: &str = "spotify_oauth_pending";
const ACCOUNT_EVENT: &str = "spotify://account-changed";
const LOGIN_SECONDS: u64 = 300;

fn client_id() -> Option<&'static str> {
    option_env!("SPOTIBAI_SPOTIFY_CLIENT_ID")
        .map(str::trim)
        .filter(|id| !id.is_empty())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Account {
    configured: bool,
    #[cfg(desktop)]
    desktop_redirect: String,
    profile: Option<Profile>,
    connecting: bool,
    error: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct StoredSession {
    client_id: String,
    refresh: String,
    profile: Profile,
}

struct Access {
    token: String,
    expires: Instant,
}

#[derive(Deserialize, Serialize)]
struct Pending {
    client_id: String,
    state: String,
    verifier: String,
    redirect: String,
    expires: i64,
}

#[derive(Default)]
struct Session {
    loaded: bool,
    stored: Option<StoredSession>,
    access: Option<Access>,
    pending: Option<Pending>,
    #[cfg(desktop)]
    listener: Option<async_runtime::JoinHandle<()>>,
    error: Option<String>,
}

impl Session {
    fn account(&self) -> Account {
        Account {
            configured: client_id().is_some(),
            #[cfg(desktop)]
            desktop_redirect: loopback::default_redirect().into(),
            profile: self.stored.as_ref().map(|stored| stored.profile.clone()),
            connecting: self.pending.is_some(),
            error: self.error.clone(),
        }
    }

    fn set_access(&mut self, access_token: String, expires_in: u64) {
        self.access = Some(Access {
            token: access_token,
            expires: Instant::now() + Duration::from_secs(expires_in.min(3600).saturating_sub(30)),
        });
    }
}

#[derive(Clone)]
pub(crate) struct Controller {
    app: AppHandle,
    pub(crate) client: SpotifyClient,
    session: Arc<Mutex<Session>>,
}

pub(crate) fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let controller = Controller {
        app: app.handle().clone(),
        client: SpotifyClient::new()?,
        session: Arc::default(),
    };
    app.manage(controller.clone());
    #[cfg(mobile)]
    mobile_listener(app, controller);
    Ok(())
}

impl Controller {
    async fn load(&self, session: &mut Session) -> Result<(), String> {
        if session.loaded {
            return Ok(());
        }
        if let Some(id) = client_id() {
            let stored = self.read::<StoredSession>(SESSION_KEY).await?;
            if stored.as_ref().is_some_and(|stored| stored.client_id != id) {
                self.remove(SESSION_KEY).await?;
            } else {
                session.stored = stored;
            }
            #[cfg(mobile)]
            if let Some(pending) = self.read::<Pending>(PENDING_KEY).await? {
                if pending.client_id == id
                    && pending.expires > chrono::Utc::now().timestamp()
                    && session.stored.is_none()
                {
                    self.expire_mobile(pending.state.clone(), pending.expires);
                    session.pending = Some(pending);
                } else {
                    self.remove(PENDING_KEY).await?;
                }
            }
        }
        session.loaded = true;
        Ok(())
    }

    async fn read<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>, String> {
        let raw = self
            .app
            .secure_store()
            .get(key)
            .await
            .map_err(|_| "Could not read Spotify credentials from secure storage.")?;
        Ok(raw.and_then(|data| serde_json::from_str(&data).ok()))
    }

    async fn write(&self, key: &str, value: &impl Serialize) -> Result<(), String> {
        let data =
            serde_json::to_string(value).map_err(|_| "Could not prepare Spotify credentials.")?;
        self.app
            .secure_store()
            .set(key, &data)
            .await
            .map_err(|_| "Could not save Spotify credentials in secure storage.".into())
    }

    async fn remove(&self, key: &str) -> Result<(), String> {
        self.app
            .secure_store()
            .delete(key)
            .await
            .map_err(|_| "Could not remove Spotify credentials from secure storage.".into())
    }

    fn publish(&self, session: &Session) {
        let _ = self.app.emit(ACCOUNT_EVENT, session.account());
    }

    async fn connect(&self, desktop_redirect: Option<String>) -> Result<Account, String> {
        let id = client_id().ok_or("Spotify connection is unavailable in this build.")?;
        let mut session = self.session.lock().await;
        self.load(&mut session).await?;
        if session.pending.is_some() || session.stored.is_some() {
            return Ok(session.account());
        }
        #[cfg(desktop)]
        let (listener, redirect) = loopback::bind(desktop_redirect.as_deref()).await?;
        #[cfg(mobile)]
        let redirect = { let _ = desktop_redirect; mobile_redirect()? };
        let auth = spotify::authorization(id, &redirect).map_err(|error| error.to_string())?;
        let pending = Pending {
            client_id: id.into(),
            verifier: auth.verifier,
            state: auth.state.clone(),
            redirect,
            expires: chrono::Utc::now().timestamp() + LOGIN_SECONDS as i64,
        };
        #[cfg(mobile)]
        self.write(PENDING_KEY, &pending).await?;
        session.pending = Some(pending);
        session.error = None;
        if self
            .app
            .opener()
            .open_url(auth.url.as_str(), None::<&str>)
            .is_err()
        {
            self.clear_pending(&mut session).await?;
            return Err("Could not open Spotify sign-in in your browser.".into());
        }
        #[cfg(desktop)]
        {
            let controller = self.clone();
            let redirect = session
                .pending
                .as_ref()
                .expect("started sign-in")
                .redirect
                .clone();
            session.listener = Some(async_runtime::spawn(async move {
                let callback = loopback::receive(listener, &redirect, &auth.state).await;
                controller.finish(&auth.state, callback).await;
            }));
        }
        #[cfg(mobile)]
        self.expire_mobile(
            auth.state,
            session.pending.as_ref().expect("started sign-in").expires,
        );
        self.publish(&session);
        Ok(session.account())
    }

    async fn clear_pending(&self, session: &mut Session) -> Result<(), String> {
        #[cfg(mobile)]
        self.remove(PENDING_KEY).await?;
        session.pending = None;
        Ok(())
    }

    async fn cancel(&self) -> Result<Account, String> {
        let mut session = self.session.lock().await;
        self.load(&mut session).await?;
        if session.pending.is_some() {
            self.clear_pending(&mut session).await?;
        }
        #[cfg(desktop)]
        if let Some(listener) = session.listener.take() {
            listener.abort();
        }
        session.error = None;
        self.publish(&session);
        Ok(session.account())
    }

    async fn finish(&self, state: &str, callback: Option<Callback>) {
        let mut session = self.session.lock().await;
        if !session
            .pending
            .as_ref()
            .is_some_and(|pending| pending.state == state)
        {
            return;
        }
        #[cfg(desktop)]
        session.listener.take();
        let result = self.complete(&mut session, callback).await;
        session.error = result.err();
        self.publish(&session);
    }

    async fn complete(
        &self,
        session: &mut Session,
        callback: Option<Callback>,
    ) -> Result<(), String> {
        let pending = session.pending.take().expect("matched pending sign-in");
        self.clear_pending(session).await?;
        let code = match callback {
            Some(Callback::Code(code)) if pending.expires > chrono::Utc::now().timestamp() => code,
            Some(Callback::Denied) => return Err("Spotify sign-in was declined.".into()),
            _ => return Err("Spotify sign-in timed out. Try again.".into()),
        };
        let tokens = self
            .client
            .exchange(
                &pending.client_id,
                &pending.redirect,
                &pending.verifier,
                &code,
            )
            .await
            .map_err(|error| error.to_string())?;
        let refresh = tokens
            .refresh_token
            .ok_or("Spotify did not return a session. Try signing in again.")?;
        let profile = self
            .client
            .profile(&tokens.access_token)
            .await
            .map_err(|error| error.to_string())?;
        let stored = StoredSession {
            client_id: pending.client_id,
            refresh,
            profile,
        };
        self.write(SESSION_KEY, &stored).await?;
        session.stored = Some(stored);
        session.set_access(tokens.access_token, tokens.expires_in);
        Ok(())
    }

    async fn refresh(&self, session: &mut Session) -> Result<(), String> {
        let stored = session
            .stored
            .as_mut()
            .ok_or("Connect Spotify to view your library.")?;
        let Tokens {
            access_token,
            refresh_token,
            expires_in,
        } = match self
            .client
            .refresh(&stored.client_id, &stored.refresh)
            .await
        {
            Ok(tokens) => tokens,
            Err(Error::Unauthorized) => {
                self.remove(SESSION_KEY).await?;
                session.stored = None;
                session.access = None;
                session.error = Some("Spotify access expired. Sign in again to reconnect.".into());
                self.publish(session);
                return Err(Error::Unauthorized.to_string());
            }
            Err(error) => return Err(error.to_string()),
        };
        if let Some(refresh) = refresh_token {
            stored.refresh = refresh;
            self.write(SESSION_KEY, stored).await?;
        }
        session.set_access(access_token, expires_in);
        Ok(())
    }

    // Returns a token without holding the session lock across the Spotify request.
    pub(crate) async fn access_token(&self, force_refresh: bool) -> Result<String, String> {
        let mut session = self.session.lock().await;
        self.load(&mut session).await?;
        if force_refresh
            || !session
                .access
                .as_ref()
                .is_some_and(|access| access.expires > Instant::now())
        {
            self.refresh(&mut session).await?;
        }
        Ok(session.access.as_ref().expect("refreshed access").token.clone())
    }

    async fn page(
        &self,
        section: LibrarySection,
        id: Option<&str>,
        offset: u32,
    ) -> Result<LibraryPage, String> {
        let token = self.access_token(false).await?;
        match self.client.page(section, id, offset, &token).await {
            Err(Error::Unauthorized) => {
                let token = self.access_token(true).await?;
                self.client.page(section, id, offset, &token).await
            }
            other => other,
        }
        .map_err(|error| error.to_string())
    }
}

#[tauri::command]
pub(crate) async fn spotify_account(spotify: State<'_, Controller>) -> Result<Account, String> {
    let mut session = spotify.session.lock().await;
    spotify.load(&mut session).await?;
    Ok(session.account())
}

#[tauri::command]
pub(crate) async fn spotify_connect(spotify: State<'_, Controller>, desktop_redirect: Option<String>) -> Result<Account, String> {
    spotify.connect(desktop_redirect).await
}

#[tauri::command]
pub(crate) async fn spotify_cancel(spotify: State<'_, Controller>) -> Result<Account, String> {
    spotify.cancel().await
}

#[tauri::command]
pub(crate) async fn spotify_disconnect(spotify: State<'_, Controller>) -> Result<Account, String> {
    let mut session = spotify.session.lock().await;
    spotify.load(&mut session).await?;
    if session.pending.is_some() {
        return Err("Cancel Spotify sign-in before disconnecting.".into());
    }
    spotify.remove(SESSION_KEY).await?;
    session.stored = None;
    session.access = None;
    session.error = None;
    spotify.publish(&session);
    Ok(session.account())
}

#[tauri::command]
pub(crate) async fn spotify_library_page(
    spotify: State<'_, Controller>,
    section: LibrarySection,
    id: Option<String>,
    offset: u32,
) -> Result<LibraryPage, String> {
    spotify.page(section, id.as_deref(), offset).await
}

#[tauri::command]
pub(crate) fn spotify_open(app: AppHandle, kind: ResourceKind, id: String) -> Result<(), String> {
    let url = kind.url(&id).map_err(|error| error.to_string())?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "Could not open Spotify.".into())
}

#[cfg(mobile)]
fn mobile_redirect() -> Result<String, String> {
    const DEFAULT: &str = "https://drakaniia.github.io/Spotibai/spotify-callback.html";
    let configured = option_env!("SPOTIBAI_SPOTIFY_MOBILE_REDIRECT_URI")
        .map(str::trim)
        .filter(|redirect| !redirect.is_empty());
    let redirect = url::Url::parse(configured.unwrap_or(DEFAULT))
        .map_err(|_| "Invalid Spotify sign-in callback configuration.")?;
    if redirect.scheme() != "https"
        || redirect.host_str().is_none()
        || !redirect.username().is_empty()
        || redirect.password().is_some()
        || redirect.query().is_some()
        || redirect.fragment().is_some()
    {
        return Err("Spotify mobile sign-in requires a valid HTTPS callback.".into());
    }
    Ok(redirect.into())
}

#[cfg(mobile)]
fn mobile_listener(app: &tauri::App, controller: Controller) {
    use tauri_plugin_deep_link::DeepLinkExt;

    let receive = controller.clone();
    app.deep_link()
        .on_open_url(move |event| receive.receive_mobile(event.urls()));
    if let Ok(Some(urls)) = app.deep_link().get_current() {
        controller.receive_mobile(urls);
    }
}

#[cfg(mobile)]
impl Controller {
    fn expire_mobile(&self, state: String, expires: i64) {
        let controller = self.clone();
        async_runtime::spawn(async move {
            let seconds = (expires - chrono::Utc::now().timestamp()).max(0) as u64;
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            controller.finish(&state, None).await;
        });
    }

    fn receive_mobile(&self, urls: Vec<url::Url>) {
        let controller = self.clone();
        async_runtime::spawn(async move {
            for url in urls {
                if url.scheme() != "com.spotibai.ytm"
                    || url.host_str() != Some("spotify")
                    || url.path() != "/callback"
                    || !url.username().is_empty()
                    || url.password().is_some()
                    || url.port().is_some()
                    || url.fragment().is_some()
                {
                    continue;
                }
                let mut session = controller.session.lock().await;
                if controller.load(&mut session).await.is_err() {
                    return;
                }
                let matched = session.pending.as_ref().and_then(|pending| {
                    spotify::parse_callback(&url, &pending.state)
                        .map(|callback| (pending.state.clone(), callback))
                });
                drop(session);
                if let Some((state, callback)) = matched {
                    controller.finish(&state, Some(callback)).await;
                    return;
                }
            }
        });
    }
}
