mod spotify;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_spotibai_secure_store::init());
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_deep_link::init());
    builder
        .setup(spotify::setup)
        .invoke_handler(tauri::generate_handler![
            spotify_request,
            spotify::spotify_account,
            spotify::spotify_connect,
            spotify::spotify_disconnect,
            spotify::spotify_cancel,
            spotify::spotify_library_page,
            spotify::spotify_open,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Spotibai");
}

#[tauri::command]
async fn spotify_request(
    controller: tauri::State<'_, spotify::Controller>,
    request: spotibai_core::spotify::Request,
    offset: u32,
) -> Result<serde_json::Value, String> {
    use spotibai_core::spotify::Error;
    for refresh in [false, true] {
        let token = controller.access_token(refresh).await?;
        match controller.client.request(&token, &request, offset).await {
            Err(Error::Unauthorized) if !refresh => continue,
            Err(Error::Forbidden) => return Err(
                "Spotify denied this action. Check your plan, app access and playlist permissions."
                    .into(),
            ),
            result => return result.map_err(|error| error.to_string()),
        }
    }
    Err("Reconnect Spotify.".into())
}
