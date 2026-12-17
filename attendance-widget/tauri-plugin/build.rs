const COMMANDS: &[&str] = &[
    "install",
    "supply",
    "forget",
    "background_refresh_state",
    "open_settings",
    "follow_opened_page",
    "take_opened_page",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).ios_path("ios").build();
}
