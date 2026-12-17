use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSBundle;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process,
};
use tauri::{plugin::TauriPlugin, ActivationPolicy, App, Manager, Runtime, Window, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

pub const LAUNCHED_AT_LOGIN_ARGUMENT: &str = "--launched-at-login";
const REGISTERED_MARKER_FILE: &str = "launch-at-login-registered";
const SYSTEM_APPLICATIONS_FOLDER: &str = "/Applications";
const PERSONAL_APPLICATIONS_FOLDER: &str = "Applications";
const BUNDLE_EXTENSION: &str = "app";
const MAIN_WINDOW_LABEL: &str = "main";

pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri_plugin_autostart::init(
        MacosLauncher::LaunchAgent,
        Some(vec![LAUNCHED_AT_LOGIN_ARGUMENT]),
    )
}

pub fn is_login_launch() -> bool {
    is_login_launch_of(env::args())
}

pub fn exit_when_another_instance_runs() {
    if is_login_launch() && another_instance_runs() {
        process::exit(0);
    }
}

pub fn start<R: Runtime>(app: &mut App<R>) {
    if is_login_launch() {
        app.set_activation_policy(ActivationPolicy::Accessory);
    }
    register_once(app);
}

pub fn become_regular_on_focus<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if !matches!(event, WindowEvent::Focused(true)) || window.label() != MAIN_WINDOW_LABEL {
        return;
    }
    if !is_login_launch() {
        return;
    }
    if let Err(error) = window
        .app_handle()
        .set_activation_policy(ActivationPolicy::Regular)
    {
        eprintln!("the app kept its menu bar only policy after its window took focus: {error}");
    }
}

fn is_login_launch_of(arguments: impl IntoIterator<Item = String>) -> bool {
    arguments
        .into_iter()
        .skip(1)
        .any(|argument| argument == LAUNCHED_AT_LOGIN_ARGUMENT)
}

fn another_instance_runs() -> bool {
    let Some(identifier) = NSBundle::mainBundle().bundleIdentifier() else {
        return false;
    };
    let own_process = process::id();
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&identifier)
        .iter()
        .any(|running| u32::try_from(running.processIdentifier()).ok() != Some(own_process))
}

fn register_once<R: Runtime>(app: &App<R>) {
    let marker = match app.path().app_data_dir() {
        Ok(folder) => folder.join(REGISTERED_MARKER_FILE),
        Err(error) => return eprintln!("launch at login was not considered: {error}"),
    };
    let executable = match env::current_exe().and_then(fs::canonicalize) {
        Ok(executable) => executable,
        Err(error) => return eprintln!("launch at login was not considered: {error}"),
    };
    let home = env::var_os("HOME").map(PathBuf::from);
    if !should_register(&executable, home.as_deref(), marker.exists()) {
        return;
    }
    if let Err(error) = app.autolaunch().enable() {
        return eprintln!("the app was not registered to open at login: {error}");
    }
    if let Err(error) = write_marker(&marker) {
        eprintln!(
            "the app opens at login but could not note it at {}: {error}",
            marker.display()
        );
    }
}

fn write_marker(marker: &Path) -> io::Result<()> {
    if let Some(folder) = marker.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(marker, [])
}

fn should_register(executable: &Path, home: Option<&Path>, is_registered: bool) -> bool {
    if is_registered {
        return false;
    }
    let Some(folder) = folder_holding_the_bundle(executable) else {
        return false;
    };
    folder == Path::new(SYSTEM_APPLICATIONS_FOLDER)
        || home.is_some_and(|home| folder == home.join(PERSONAL_APPLICATIONS_FOLDER))
}

fn folder_holding_the_bundle(executable: &Path) -> Option<&Path> {
    let bundle = executable.parent()?.parent()?.parent()?;
    if bundle.extension()? != BUNDLE_EXTENSION {
        return None;
    }
    bundle.parent()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/sample";

    fn registers(executable: &str, is_registered: bool) -> bool {
        should_register(Path::new(executable), Some(Path::new(HOME)), is_registered)
    }

    #[test]
    fn an_app_in_an_applications_folder_registers_once() {
        let installed = "/Applications/Intern Kim.app/Contents/MacOS/internkim-tauri";
        assert!(registers(installed, false));
        assert!(!registers(installed, true));
        let personal = "/Users/sample/Applications/Intern Kim.app/Contents/MacOS/internkim-tauri";
        assert!(registers(personal, false));
    }

    #[test]
    fn an_app_anywhere_else_registers_nothing() {
        for executable in [
            "/Volumes/Intern Kim/Intern Kim.app/Contents/MacOS/internkim-tauri",
            "/Users/sample/Downloads/Intern Kim.app/Contents/MacOS/internkim-tauri",
            "/Applications/Tools/Intern Kim.app/Contents/MacOS/internkim-tauri",
            "/Users/sample/code/src-tauri/target/debug/internkim-tauri",
            "/Applications/internkim-tauri",
        ] {
            assert!(!registers(executable, false), "{executable}");
        }
        assert!(!should_register(
            Path::new("/Users/sample/Applications/Intern Kim.app/Contents/MacOS/internkim-tauri"),
            None,
            false
        ));
    }

    #[test]
    fn only_the_argument_after_the_program_marks_a_login_launch() {
        let arguments =
            |list: &[&str]| list.iter().map(|each| each.to_string()).collect::<Vec<_>>();
        assert!(is_login_launch_of(arguments(&[
            "internkim-tauri",
            "--launched-at-login"
        ])));
        assert!(!is_login_launch_of(arguments(&["internkim-tauri"])));
        assert!(!is_login_launch_of(arguments(&["--launched-at-login"])));
        assert!(!is_login_launch_of(arguments(&[
            "internkim-tauri",
            "--launched-at-login=no"
        ])));
    }
}
