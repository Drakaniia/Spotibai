fn main() {
    for setting in [
        "SPOTIBAI_SPOTIFY_CLIENT_ID",
        "SPOTIBAI_SPOTIFY_DESKTOP_REDIRECT_URI",
        "SPOTIBAI_SPOTIFY_MOBILE_REDIRECT_URI",
    ] {
        configure(setting);
    }
    tauri_build::build()
}

fn configure(setting: &str) {
    println!("cargo:rerun-if-env-changed={setting}");
    println!("cargo:rerun-if-changed=../../../.env");
    if std::env::var_os(setting).is_none() {
        if let Ok(file) = std::fs::read_to_string("../../../.env") {
            for line in file.lines() {
                if let Some((key, value)) = line.split_once('=') {
                    let id = value.trim().trim_matches(['"', '\'']);
                    if key.trim() == setting && !id.is_empty() && !id.chars().any(char::is_control)
                    {
                        println!("cargo:rustc-env={setting}={id}");
                        break;
                    }
                }
            }
        }
    }
}
