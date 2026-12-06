use tauri::{
    Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};

pub mod models;
#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

#[cfg(desktop)]
pub use desktop::SecureStore;
#[cfg(mobile)]
pub use mobile::SecureStore;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Tauri(#[from] tauri::Error),
    #[cfg(mobile)]
    #[error(transparent)]
    PluginInvoke(#[from] tauri::plugin::mobile::PluginInvokeError),
    #[cfg(desktop)]
    #[error("keyring: {0}")]
    Keyring(String),
    #[cfg(mobile)]
    #[error("secure store lock poisoned")]
    Poisoned,
}

impl serde::Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub trait SecureStoreExt<R: Runtime> {
    fn secure_store(&self) -> &SecureStore<R>;
}

impl<R: Runtime, T: Manager<R>> SecureStoreExt<R> for T {
    fn secure_store(&self) -> &SecureStore<R> {
        self.state::<SecureStore<R>>().inner()
    }
}

/// Rust-only plugin: secrets are never exposed to frontend IPC commands (SPEC §6.3).
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("spotibai-secure-store")
        .setup(|app, api| {
            #[cfg(mobile)]
            let store = mobile::init(app, api)?;
            #[cfg(desktop)]
            let store = desktop::init(app, api)?;
            app.manage(store);
            Ok(())
        })
        .build()
}
