use jni::objects::{GlobalRef, JClass, JValue};
use jni::{JNIEnv, JavaVM};
use std::sync::OnceLock;

struct JniBridge {
    vm: JavaVM,
    class: GlobalRef,
}

static INSTALLER_BRIDGE: OnceLock<JniBridge> = OnceLock::new();

#[no_mangle]
pub extern "system" fn Java_com_spotibai_spotify_InstallerBridge_registerNative(
    env: JNIEnv,
    class: JClass,
) {
    if INSTALLER_BRIDGE.get().is_some() {
        return;
    }
    let Ok(vm) = env.get_java_vm() else {
        return;
    };
    let Ok(class_ref) = env.new_global_ref(class) else {
        return;
    };
    let _ = INSTALLER_BRIDGE.set(JniBridge {
        vm,
        class: class_ref,
    });
}

fn call_string_method(method: &str, arg: &str) -> Result<String, String> {
    let bridge = INSTALLER_BRIDGE
        .get()
        .ok_or_else(|| "Android installer bridge is not initialized.".to_string())?;
    let mut env = bridge
        .vm
        .attach_current_thread()
        .map_err(|e| format!("JNI attach failed: {e}"))?;
    let j_arg = env
        .new_string(arg)
        .map_err(|e| format!("JNI string error: {e}"))?;
    let ret = env
        .call_static_method(
            &bridge.class,
            method,
            "(Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(&j_arg)],
        )
        .map_err(|e| {
            let _ = env.exception_clear();
            format!("Installer call failed: {e}")
        })?
        .l()
        .map_err(|e| format!("Invalid installer return value: {e}"))?;
    let s: String = env
        .get_string((&ret).into())
        .map_err(|e| format!("JNI read error: {e}"))?
        .into();
    Ok(s)
}

pub fn install_apk(path: &str) -> Result<String, String> {
    let res = call_string_method("installApk", path)?;
    if let Some(err) = res.strip_prefix("error:") {
        Err(err.to_string())
    } else {
        Ok(res)
    }
}

pub fn open_url(url: &str) -> Result<(), String> {
    let res = call_string_method("openUrl", url)?;
    if let Some(err) = res.strip_prefix("error:") {
        Err(err.to_string())
    } else {
        Ok(())
    }
}
