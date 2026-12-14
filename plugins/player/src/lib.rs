use tauri::{
    Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};

pub mod models;
#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

pub use models::{
    LevelSlice, LoadAndPlayRequest, NavigationRequest, PlayerEvent, PlayerStatus, SeekRequest,
};

#[cfg(desktop)]
pub use desktop::Player;
#[cfg(mobile)]
pub use mobile::Player;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Tauri(#[from] tauri::Error),
    #[cfg(mobile)]
    #[error(transparent)]
    PluginInvoke(#[from] tauri::plugin::mobile::PluginInvokeError),
}

impl serde::Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub trait PlayerExt<R: Runtime> {
    fn player(&self) -> &Player<R>;
}

impl<R: Runtime, T: Manager<R>> PlayerExt<R> for T {
    fn player(&self) -> &Player<R> {
        self.state::<Player<R>>().inner()
    }
}

#[tauri::command]
async fn load_and_play<R: Runtime>(
    app: tauri::AppHandle<R>,
    payload: LoadAndPlayRequest,
) -> Result<PlayerStatus> {
    app.player().load_and_play(payload).await
}

#[tauri::command]
async fn pause<R: Runtime>(app: tauri::AppHandle<R>) -> Result<PlayerStatus> {
    app.player().pause().await
}

#[tauri::command]
async fn resume<R: Runtime>(app: tauri::AppHandle<R>) -> Result<PlayerStatus> {
    app.player().resume().await
}

#[tauri::command]
async fn seek<R: Runtime>(
    app: tauri::AppHandle<R>,
    payload: SeekRequest,
) -> Result<PlayerStatus> {
    app.player().seek(payload).await
}

#[tauri::command]
async fn stop<R: Runtime>(app: tauri::AppHandle<R>) -> Result<PlayerStatus> {
    app.player().stop().await
}

#[tauri::command]
async fn status<R: Runtime>(app: tauri::AppHandle<R>) -> Result<PlayerStatus> {
    app.player().status().await
}

#[tauri::command]
async fn set_navigation<R: Runtime>(
    app: tauri::AppHandle<R>,
    payload: NavigationRequest,
) -> Result<()> {
    app.player().set_navigation(payload).await
}

#[tauri::command]
async fn take_levels<R: Runtime>(app: tauri::AppHandle<R>) -> Result<Vec<LevelSlice>> {
    app.player().take_levels().await
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("spotibai-player")
        .invoke_handler(tauri::generate_handler![
            load_and_play,
            pause,
            resume,
            seek,
            stop,
            status,
            set_navigation,
            take_levels,
        ])
        .setup(|app, api| {
            #[cfg(mobile)]
            let player = mobile::init(app, api)?;
            #[cfg(desktop)]
            let player = desktop::init(app, api)?;
            app.manage(player);
            Ok(())
        })
        .build()
}
