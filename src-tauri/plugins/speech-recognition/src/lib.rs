use tauri::{
    plugin::{Builder, TauriPlugin},
    Runtime,
};

#[cfg(target_os = "android")]
const ANDROID_PACKAGE: &str = "ai.intern.kim";
#[cfg(target_os = "android")]
const ANDROID_CLASS: &str = "SpeechRecognitionPlugin";

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_speech_recognition);

const PRESENCE_SCRIPT: &str = "Object.defineProperty(window, '__INTERNKIM_SPEECH_RECOGNITION__', { value: true });";

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("speech-recognition")
        .js_init_script(PRESENCE_SCRIPT)
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _api.register_android_plugin(ANDROID_PACKAGE, ANDROID_CLASS)?;
            #[cfg(target_os = "ios")]
            _api.register_ios_plugin(init_plugin_speech_recognition)?;
            Ok(())
        })
        .build()
}
