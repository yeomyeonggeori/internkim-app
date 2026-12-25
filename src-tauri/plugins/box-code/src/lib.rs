mod address;
mod handed_code;
#[cfg(target_os = "android")]
mod network_permission;
mod reading;

use handed_code::HandedCodes;
use reading::ReadFailure;
use tauri::{
    plugin::{Builder, TauriPlugin},
    AppHandle, Manager, Runtime,
};

const TAKES_HANDED_CODES: bool = cfg!(any(target_os = "macos", target_os = "ios", target_os = "android"));

fn presence_script() -> String {
    format!("Object.defineProperty(window, '__INTERNKIM_BOX_CODE__', {{ value: {{ takesHandedCodes: {TAKES_HANDED_CODES} }} }});")
}

#[tauri::command]
async fn read<R: Runtime>(app: AppHandle<R>, addresses: Vec<String>, public_key: String) -> Result<String, ReadFailure> {
    #[cfg(target_os = "android")]
    app.state::<network_permission::LocalNetwork<R>>().ask().await?;
    #[cfg(not(target_os = "android"))]
    let _ = app;
    tauri::async_runtime::spawn_blocking(move || reading::read_code(&addresses, &public_key))
        .await
        .map_err(|error| ReadFailure::Unreachable { detail: error.to_string() })?
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    let plugin = Builder::new("box-code")
        .js_init_script(presence_script())
        .invoke_handler(tauri::generate_handler![
            read,
            handed_code::follow_handed_code,
            handed_code::take_handed_code
        ])
        .setup(|app, _api| {
            app.manage(HandedCodes::default());
            #[cfg(target_os = "android")]
            app.manage(network_permission::LocalNetwork::register(_api)?);
            Ok(())
        });
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
    let plugin = plugin.on_event(handed_code::keep_code_handed_by_a_box_page);
    plugin.build()
}
