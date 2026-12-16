use tauri::{
    plugin::{Builder, TauriPlugin},
    Runtime,
};

#[cfg(not(mobile))]
mod unavailable;

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_store_purchase);

#[cfg(target_os = "ios")]
const PRESENCE_SCRIPT: &str = "Object.defineProperty(window, '__INTERNKIM_STORE_PURCHASE__', { value: true });";

#[cfg(target_os = "android")]
const PRESENCE_SCRIPT: &str = "Object.defineProperty(window, '__INTERNKIM_STORE_PURCHASE__', { value: 'google_play' });";

#[cfg(target_os = "android")]
const ANDROID_PACKAGE: &str = "ai.intern.kim.storepurchase";
#[cfg(target_os = "android")]
const ANDROID_CLASS: &str = "StorePurchasePlugin";

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    let builder = Builder::new("store-purchase");
    #[cfg(mobile)]
    let builder = builder.js_init_script(PRESENCE_SCRIPT);
    #[cfg(not(mobile))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        unavailable::products,
        unavailable::purchase,
        unavailable::finish,
        unavailable::unfinished,
        unavailable::manage_subscriptions
    ]);
    builder
        .setup(|_app, _api| {
            #[cfg(target_os = "ios")]
            _api.register_ios_plugin(init_plugin_store_purchase)?;
            #[cfg(target_os = "android")]
            _api.register_android_plugin(ANDROID_PACKAGE, ANDROID_CLASS)?;
            Ok(())
        })
        .build()
}
