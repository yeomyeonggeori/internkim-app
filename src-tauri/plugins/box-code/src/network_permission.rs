use crate::reading::ReadFailure;
use tauri::{plugin::PluginHandle, Runtime};

const ANDROID_PACKAGE: &str = "ai.intern.kim";
const ANDROID_CLASS: &str = "LocalNetworkPlugin";

pub struct LocalNetwork<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> LocalNetwork<R> {
    pub fn register(api: tauri::plugin::PluginApi<R, ()>) -> Result<Self, tauri::plugin::mobile::PluginInvokeError> {
        api.register_android_plugin(ANDROID_PACKAGE, ANDROID_CLASS).map(Self)
    }

    pub async fn ask(&self) -> Result<(), ReadFailure> {
        self.0
            .run_mobile_plugin_async::<serde_json::Value>("allow", ())
            .await
            .map(|_| ())
            .map_err(|refusal| {
                eprintln!("the app may not reach this network: {refusal}");
                ReadFailure::NetworkRefused
            })
    }
}
