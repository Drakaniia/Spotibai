use crate::downloads::DownloadService;
use jni::objects::{JClass, JString};
use jni::JNIEnv;
use std::sync::OnceLock;

static DOWNLOAD_SERVICE: OnceLock<DownloadService> = OnceLock::new();

pub fn register(service: DownloadService) {
    let _ = DOWNLOAD_SERVICE.set(service);
}

fn read_jstring(env: &mut JNIEnv, input: &JString) -> Option<String> {
    if input.is_null() {
        return None;
    }
    env.get_string(input).ok().map(|s| s.into())
}

#[no_mangle]
pub extern "system" fn Java_com_spotibai_spotify_DownloadBridge_sendCommand(
    mut env: JNIEnv,
    _class: JClass,
    cmd_json: JString,
) {
    let Some(service) = DOWNLOAD_SERVICE.get() else {
        return;
    };
    let Some(raw) = read_jstring(&mut env, &cmd_json) else {
        return;
    };
    service.handle_raw_message(&raw);
}

/// Returns `"<absolute_path>\n<mime>"` for a verified download inside downloads_dir, or `""`.
#[no_mangle]
pub extern "system" fn Java_com_spotibai_spotify_DownloadBridge_resolveAudioPath<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    video_id: JString<'local>,
) -> JString<'local> {
    let Some(service) = DOWNLOAD_SERVICE.get() else {
        return env.new_string("").unwrap_or_else(|_| JString::default());
    };
    let Some(id) = read_jstring(&mut env, &video_id) else {
        return env.new_string("").unwrap_or_else(|_| JString::default());
    };
    let payload = match service.resolve_audio_file(&id) {
        Some((path, mime)) => format!("{}\n{}", path.to_string_lossy(), mime),
        None => String::new(),
    };
    env.new_string(payload)
        .unwrap_or_else(|_| JString::default())
}
