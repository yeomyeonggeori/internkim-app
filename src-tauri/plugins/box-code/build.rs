const COMMANDS: &[&str] = &["read", "follow_handed_code", "take_handed_code"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).build();
}
