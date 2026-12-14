const COMMANDS: &[&str] = &[
    "load_and_play",
    "pause",
    "resume",
    "seek",
    "stop",
    "status",
    "set_navigation",
    "take_levels",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .build();
}
