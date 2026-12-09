const COMMANDS: &[&str] = &["register_listener", "remove_listener", "set_accessory_bar", "system_insets"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).ios_path("ios").build();
}
