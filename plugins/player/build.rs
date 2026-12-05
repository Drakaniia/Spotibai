const COMMANDS: &[&str] = &[
    "load_and_play",
    "pause",
    "resume",
    "seek",
    "stop",
    "status",
    "set_navigation",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .build();
}
