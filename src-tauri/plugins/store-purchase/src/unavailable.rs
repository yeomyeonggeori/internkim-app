const ONLY_IN_THE_IPHONE_APP: &str = "in-app purchase is only available in the iPhone app";

fn refuse() -> Result<(), String> {
    Err(ONLY_IN_THE_IPHONE_APP.to_string())
}

#[tauri::command]
pub fn products() -> Result<(), String> {
    refuse()
}

#[tauri::command]
pub fn purchase() -> Result<(), String> {
    refuse()
}

#[tauri::command]
pub fn finish() -> Result<(), String> {
    refuse()
}

#[tauri::command]
pub fn unfinished() -> Result<(), String> {
    refuse()
}

#[tauri::command]
pub fn manage_subscriptions() -> Result<(), String> {
    refuse()
}
