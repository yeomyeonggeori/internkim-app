const COMMANDS: &[&str] = &["products", "purchase", "finish", "unfinished", "manage_subscriptions"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).ios_path("ios").build();
}
