use crate::adblock::{noop_mp3_bytes, noop_mp4_bytes, AdblockState, NetworkDecision};
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jint, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use std::sync::OnceLock;

static ADBLOCK_STATE: OnceLock<AdblockState> = OnceLock::new();

pub fn register(state: AdblockState) {
    let _ = ADBLOCK_STATE.set(state);
}

fn read_jstring(env: &mut JNIEnv, input: &JString) -> Option<String> {
    if input.is_null() {
        return None;
    }
    env.get_string(input).ok().map(|s| s.into())
}

#[no_mangle]
pub extern "system" fn Java_com_spotibai_spotify_AdblockBridge_checkUrl(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
    source_url: JString,
    resource_type: JString,
    method: JString,
) -> jint {
    let Some(state) = ADBLOCK_STATE.get() else {
        return 0;
    };
    let Some(url) = read_jstring(&mut env, &url) else {
        return 0;
    };
    let source_url = read_jstring(&mut env, &source_url)
        .unwrap_or_else(|| crate::policy::SPOTIFY_HOME_URL.to_string());
    let resource_type =
        read_jstring(&mut env, &resource_type).unwrap_or_else(|| "other".to_string());
    let method = read_jstring(&mut env, &method).unwrap_or_else(|| "GET".to_string());

    match state.check_request(&url, &source_url, &resource_type, &method) {
        NetworkDecision::Allow => 0,
        NetworkDecision::Block => 1,
        NetworkDecision::Redirect { mime: "video/mp4", .. } => 2,
        NetworkDecision::Redirect { .. } => 3,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_spotibai_spotify_AdblockBridge_getNoopMedia<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    kind: jint,
) -> JByteArray<'local> {
    let bytes = if kind == 2 {
        noop_mp4_bytes()
    } else {
        noop_mp3_bytes()
    };
    env.byte_array_from_slice(bytes)
        .unwrap_or_else(|_| JByteArray::default())
}

#[no_mangle]
pub extern "system" fn Java_com_spotibai_spotify_AdblockBridge_isAllowedTopLevel(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
) -> jboolean {
    let allowed = read_jstring(&mut env, &url)
        .and_then(|s| url::Url::parse(&s).ok())
        .is_some_and(|u| crate::policy::is_allowed_top_level(&u));
    if allowed { JNI_TRUE } else { JNI_FALSE }
}

#[no_mangle]
pub extern "system" fn Java_com_spotibai_spotify_AdblockBridge_isAuthUrl(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
) -> jboolean {
    let auth = read_jstring(&mut env, &url)
        .and_then(|s| url::Url::parse(&s).ok())
        .is_some_and(|u| crate::policy::is_auth_host(&u));
    if auth { JNI_TRUE } else { JNI_FALSE }
}
