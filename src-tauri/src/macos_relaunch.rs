use std::{
    io,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{AppHandle, Manager, RunEvent, Runtime, RESTART_EXIT_CODE};

const OPEN_AFTER_EXIT_SCRIPT: &str =
    "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; exec /usr/bin/open \"$2\"";

static RESTART_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn relaunch_after_exit<R: Runtime>(app: &AppHandle<R>, event: &RunEvent) {
    match event {
        RunEvent::ExitRequested {
            code: Some(RESTART_EXIT_CODE),
            ..
        } => RESTART_REQUESTED.store(true, Ordering::SeqCst),
        RunEvent::Exit if RESTART_REQUESTED.load(Ordering::SeqCst) => {
            if let Err(error) = open_bundle_after_exit(app) {
                eprintln!(
                    "the app could not arrange its relaunch, so tauri relaunches it: {error}"
                );
                return;
            }
            app.cleanup_before_exit();
            std::process::exit(0);
        }
        _ => {}
    }
}

fn open_bundle_after_exit<R: Runtime>(app: &AppHandle<R>) -> io::Result<()> {
    let binary = tauri::process::current_binary(&app.env())?;
    let bundle = bundle_root(&binary).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} is not inside an app bundle", binary.display()),
        )
    })?;
    Command::new("/bin/sh")
        .arg("-c")
        .arg(OPEN_AFTER_EXIT_SCRIPT)
        .arg("sh")
        .arg(std::process::id().to_string())
        .arg(bundle)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
}

fn bundle_root(binary: &Path) -> Option<PathBuf> {
    let macos_directory = binary.parent()?;
    let contents_directory = macos_directory.parent()?;
    if macos_directory.file_name()? != "MacOS" || contents_directory.file_name()? != "Contents" {
        return None;
    }
    contents_directory.parent().map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn finds_the_bundle_a_binary_runs_from() {
        assert_eq!(
            bundle_root(Path::new(
                "/Applications/internkim.app/Contents/MacOS/internkim"
            )),
            Some(PathBuf::from("/Applications/internkim.app"))
        );
    }

    #[test]
    fn a_binary_outside_a_bundle_has_none() {
        assert_eq!(bundle_root(Path::new("/usr/local/bin/internkim")), None);
        assert_eq!(bundle_root(Path::new("/tmp/Contents/bin/internkim")), None);
    }

    #[test]
    fn the_script_waits_for_the_process_to_exit_before_opening() {
        let mut waited_on = Command::new("/bin/sleep").arg("1").spawn().unwrap();
        let waited_on_id = waited_on.id();
        let reaper = std::thread::spawn(move || waited_on.wait());
        let script = OPEN_AFTER_EXIT_SCRIPT.replace("exec /usr/bin/open", "echo");
        let started = Instant::now();
        let output = Command::new("/bin/sh")
            .arg("-c")
            .arg(script)
            .arg("sh")
            .arg(waited_on_id.to_string())
            .arg("/Applications/internkim.app")
            .output()
            .unwrap();
        reaper.join().unwrap().unwrap();
        assert!(started.elapsed() >= Duration::from_millis(900));
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            "/Applications/internkim.app"
        );
    }
}
