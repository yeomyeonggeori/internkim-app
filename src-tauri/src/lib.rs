#[cfg(target_os = "macos")]
mod app_update_menu;
#[cfg(target_os = "macos")]
mod composer_button;
#[cfg(target_os = "macos")]
mod handoff_bar;
#[cfg(target_os = "macos")]
mod handoff_bar_native;
#[cfg(target_os = "macos")]
mod language;
#[cfg(target_os = "macos")]
mod launch_at_login;
#[cfg(target_os = "macos")]
mod macos_relaunch;
#[cfg(target_os = "macos")]
mod macos_window_lifecycle;
#[cfg(target_os = "macos")]
mod menu_bar;
#[cfg(target_os = "macos")]
mod menu_bar_icon;
#[cfg(target_os = "macos")]
mod menu_bar_move_row;
#[cfg(target_os = "macos")]
mod menu_bar_native;
#[cfg(target_os = "macos")]
mod menu_bar_section_views;
#[cfg(target_os = "macos")]
mod menu_bar_sections;
#[cfg(target_os = "macos")]
mod menu_bar_update_check;
#[cfg(target_os = "macos")]
mod menu_bar_update_check_native;
#[cfg(target_os = "macos")]
mod motion;
mod startup_url;
#[cfg(target_os = "macos")]
mod voice_composer;
#[cfg(target_os = "macos")]
mod voice_composer_native;
#[cfg(target_os = "macos")]
mod voice_recorder;
#[cfg(any(target_os = "ios", target_os = "macos"))]
mod web_view_recovery;
#[cfg(desktop)]
mod window_background;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "macos")]
    launch_at_login::exit_when_another_instance_runs();
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store_purchase::init())
        .setup(|app| {
            startup_url::create_main_window(app)?;
            #[cfg(desktop)]
            window_background::paint_every_window(app)?;
            #[cfg(target_os = "macos")]
            menu_bar::install(app)?;
            #[cfg(target_os = "macos")]
            handoff_bar::install(app);
            #[cfg(target_os = "macos")]
            launch_at_login::start(app);
            Ok(())
        })
        .on_page_load(startup_url::record_on_page_load)
        .on_window_event(startup_url::sync_on_window_event);
    #[cfg(mobile)]
    let builder = builder
        .plugin(tauri_plugin_attendance_widget::init())
        .plugin(tauri_plugin_page_theme::init())
        .plugin(tauri_plugin_keyboard::init())
        .plugin(tauri_plugin_haptics::init());
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_desktop_control::init())
        .plugin(tauri_plugin_file_save::init())
        .on_window_event(window_background::repaint_on_appearance_change);
    #[cfg(target_os = "macos")]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(launch_at_login::plugin())
        .menu(app_update_menu::default_menu_with_update_check)
        .on_menu_event(app_update_menu::check_for_updates_on_click)
        .on_window_event(macos_window_lifecycle::hide_main_window_instead_of_closing)
        .on_window_event(launch_at_login::become_regular_on_focus)
        .on_window_event(menu_bar_icon::redraw_on_appearance_change);
    #[cfg(any(target_os = "android", target_os = "ios", target_os = "macos"))]
    let builder = builder
        .plugin(tauri_plugin_notifications::init())
        .plugin(tauri_plugin_foreground_notifications::init());
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    let builder =
        builder.on_web_content_process_terminate(web_view_recovery::reload_after_its_process_ended);
    #[cfg(mobile)]
    let builder = builder
        .plugin(tauri_plugin_silent_push::init())
        .plugin(tauri_plugin_attendance_activity::init())
        .plugin(tauri_plugin_back_gesture::init())
        .plugin(tauri_plugin_print_sheet::init())
        .plugin(tauri_plugin_media_save::init())
        .plugin(tauri_plugin_share_sheet::init())
        .plugin(tauri_plugin_file_download::init());
    let app = builder
        .build(tauri::generate_context!())
        .expect("the internkim app could not start");
    app.run(|app_handle, event| {
        startup_url::sync_on_run_event(app_handle, &event);
        #[cfg(target_os = "macos")]
        macos_relaunch::relaunch_after_exit(app_handle, &event);
        #[cfg(target_os = "macos")]
        macos_window_lifecycle::show_main_window_on_reopen(app_handle, event);
        #[cfg(not(target_os = "macos"))]
        let _ = (app_handle, event);
    });
}
