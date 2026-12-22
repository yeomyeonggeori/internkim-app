const COMMANDS: &[&str] = &["listen", "finish", "cancel"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).ios_path("ios").build();
}
