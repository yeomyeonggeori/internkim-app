mod opened_page;

use opened_page::OpenedPage;
use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

#[cfg(target_os = "android")]
const ANDROID_PACKAGE: &str = "ai.intern.kim.attendance";
#[cfg(target_os = "android")]
const ANDROID_CLASS: &str = "AttendanceWidgetPlugin";

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_attendance_widget);

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("attendance-widget")
        .invoke_handler(tauri::generate_handler![
            opened_page::follow_opened_page,
            opened_page::take_opened_page
        ])
        .setup(|app, _api| {
            app.manage(OpenedPage::default());
            #[cfg(target_os = "android")]
            _api.register_android_plugin(ANDROID_PACKAGE, ANDROID_CLASS)?;
            #[cfg(target_os = "ios")]
            _api.register_ios_plugin(init_plugin_attendance_widget)?;
            Ok(())
        })
        .on_event(opened_page::open_on_widget_tap)
        .build()
}
