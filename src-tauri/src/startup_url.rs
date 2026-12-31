use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};
use tauri::{
    webview::PageLoadEvent, App, AppHandle, Manager, RunEvent, Runtime, Url, Webview, WebviewUrl,
    WebviewWindowBuilder, Window, WindowEvent,
};

const MAIN_WINDOW_LABEL: &str = "main";
const APP_HOST: &str = "intern.kim";
const DEFAULT_ENTRY_URL: &str = "https://intern.kim/assistant/";
const HOME_ROUTE: &str = "assistant";
const WIDGET_ROUTE: &str = "attendance";
const LAST_COMPANY_FILE: &str = "last-company-slug";

// Kept in step with web/src/lib/company-path.ts (`reservedFirstSegments`).
const RESERVED_FIRST_SEGMENTS: &[&str] = &[
    "admin",
    "api",
    "assistant",
    "attendance",
    "auth",
    "calendar",
    "crm",
    "data-room",
    "design",
    "files",
    "flow",
    "handoff",
    "kimmini",
    "task",
    "mail",
    "manifest-apple.webmanifest",
    "memory",
    "messenger",
    "mini",
    "more",
    "oauth",
    "organization",
    "privacy",
    "room",
    "runs",
    "settings",
    "share",
    "start",
    "terms",
];

#[derive(Debug, PartialEq, Eq)]
enum UrlAction {
    Remember(String),
    Forget,
    Ignore,
}

pub struct LastCompanyMemory {
    file: Option<PathBuf>,
    saved: Mutex<Option<String>>,
}

impl LastCompanyMemory {
    fn read_from(file: Option<PathBuf>) -> Self {
        let saved = file.as_deref().and_then(read_saved_slug);
        Self {
            file,
            saved: Mutex::new(saved),
        }
    }

    fn slug(&self) -> Option<String> {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn persist(&self, next: Option<String>) {
        let mut saved = self.saved.lock().unwrap_or_else(PoisonError::into_inner);
        if *saved == next {
            return;
        }
        let Some(file) = self.file.as_deref() else {
            return;
        };
        let result = match next.as_deref() {
            Some(slug) => write_saved_slug(file, slug),
            None => remove_saved_slug(file),
        };
        if result.is_ok() {
            *saved = next;
        }
    }
}

pub fn create_main_window<R: Runtime>(app: &mut App<R>) -> Result<(), Box<dyn std::error::Error>> {
    let mut window_config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN_WINDOW_LABEL)
        .cloned()
        .ok_or("tauri.conf.json has no main window")?;
    let memory = LastCompanyMemory::read_from(storage_path(app.handle()));
    if let Some(url) = resolve_startup_url(&window_config.url, memory.slug().as_deref()) {
        window_config.url = WebviewUrl::External(url);
    }
    #[cfg(target_os = "macos")]
    if crate::launch_at_login::is_login_launch() {
        window_config.visible = false;
    }
    app.manage(memory);
    WebviewWindowBuilder::from_config(app.handle(), &window_config)?.build()?;
    Ok(())
}

pub fn record_on_page_load<R: Runtime>(
    webview: &Webview<R>,
    payload: &tauri::webview::PageLoadPayload<'_>,
) {
    if webview.label() != MAIN_WINDOW_LABEL || payload.event() != PageLoadEvent::Finished {
        return;
    }
    // During an initial load of /assistant/ the SPA may immediately redirect to /<slug>/assistant/,
    // so only forget on explicit auth/onboarding pages here; unprefixed /assistant/ is handled when
    // the window loses focus or closes.
    match classify_url(payload.url(), false) {
        UrlAction::Remember(slug) => persist_slug(webview.app_handle(), Some(slug)),
        UrlAction::Forget => persist_slug(webview.app_handle(), None),
        UrlAction::Ignore => {}
    }
}

pub fn sync_on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if window.label() != MAIN_WINDOW_LABEL {
        return;
    }
    if !matches!(
        event,
        WindowEvent::Focused(false) | WindowEvent::CloseRequested { .. }
    ) {
        return;
    }
    sync_current_url(window.app_handle());
}

pub fn sync_on_run_event<R: Runtime>(app: &AppHandle<R>, event: &RunEvent) {
    if matches!(event, RunEvent::Exit | RunEvent::ExitRequested { .. }) {
        sync_current_url(app);
    }
}

#[cfg(target_os = "macos")]
pub fn company_page_url<R: Runtime>(app: &AppHandle<R>, route: &str) -> Option<Url> {
    company_page(current_company_slug(app).as_deref(), route)
}

#[cfg(target_os = "macos")]
fn current_company_slug<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    let shown = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .and_then(|window| window.url().ok())
        .and_then(|url| match classify_url(&url, false) {
            UrlAction::Remember(slug) => Some(slug),
            _ => None,
        });
    shown.or_else(|| app.try_state::<LastCompanyMemory>()?.slug())
}

fn company_page(slug: Option<&str>, route: &str) -> Option<Url> {
    let path = match slug.filter(|candidate| is_company_slug(candidate)) {
        Some(slug) => format!("{slug}/{route}/"),
        None => format!("{route}/"),
    };
    Url::parse(&format!("https://{APP_HOST}/{path}")).ok()
}

fn sync_current_url<R: Runtime>(app: &AppHandle<R>) {
    let Some(webview) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    let Ok(url) = webview.url() else {
        return;
    };
    match classify_url(&url, true) {
        UrlAction::Remember(slug) => persist_slug(app, Some(slug)),
        UrlAction::Forget => persist_slug(app, None),
        UrlAction::Ignore => {}
    }
}

fn persist_slug<R: Runtime>(app: &AppHandle<R>, next: Option<String>) {
    if let Some(memory) = app.try_state::<LastCompanyMemory>() {
        memory.persist(next);
    }
}

fn storage_path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path()
        .app_local_data_dir()
        .ok()
        .map(|directory| directory.join(LAST_COMPANY_FILE))
}

fn resolve_startup_url(configured: &WebviewUrl, saved_slug: Option<&str>) -> Option<Url> {
    let WebviewUrl::External(url) = configured else {
        return None;
    };
    if url.as_str() != DEFAULT_ENTRY_URL {
        return None;
    }
    let slug = saved_slug.filter(|candidate| is_company_slug(candidate))?;
    company_page(Some(slug), HOME_ROUTE)
}

fn classify_url(url: &Url, forget_unprefixed_home: bool) -> UrlAction {
    if url.scheme() != "https" || url.host_str() != Some(APP_HOST) || url.port().is_some() {
        return UrlAction::Ignore;
    }
    let first = url.path().trim_start_matches('/').split('/').next().unwrap_or("");
    if is_company_slug(first) {
        return UrlAction::Remember(first.to_string());
    }
    if first == "auth" || first == "start" {
        return UrlAction::Forget;
    }
    if forget_unprefixed_home && (first.is_empty() || first == HOME_ROUTE || first == WIDGET_ROUTE) {
        return UrlAction::Forget;
    }
    UrlAction::Ignore
}

fn is_company_slug(candidate: &str) -> bool {
    let bytes = candidate.as_bytes();
    if bytes.len() < 3 || bytes.len() > 40 {
        return false;
    }
    let is_alnum = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    if !is_alnum(bytes[0]) || !is_alnum(bytes[bytes.len() - 1]) {
        return false;
    }
    if !bytes.iter().all(|&byte| is_alnum(byte) || byte == b'-') {
        return false;
    }
    !RESERVED_FIRST_SEGMENTS.contains(&candidate)
}

fn read_saved_slug(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let slug = raw.trim();
    is_company_slug(slug).then(|| slug.to_string())
}

fn write_saved_slug(path: &Path, slug: &str) -> io::Result<()> {
    if !is_company_slug(slug) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid company slug",
        ));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, slug)
}

fn remove_saved_slug(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_company_home_url_only_for_valid_slugs() {
        let default = WebviewUrl::External(Url::parse(DEFAULT_ENTRY_URL).unwrap());
        assert_eq!(
            resolve_startup_url(&default, Some("acme-corp"))
                .unwrap()
                .as_str(),
            "https://intern.kim/acme-corp/assistant/"
        );
        assert!(resolve_startup_url(&default, None).is_none());
        assert!(resolve_startup_url(&default, Some("attendance")).is_none());
        assert!(resolve_startup_url(&default, Some("auth")).is_none());
        assert!(resolve_startup_url(&default, Some("../evil")).is_none());
        assert!(resolve_startup_url(&default, Some("ab")).is_none());
        assert!(resolve_startup_url(&default, Some("Acme")).is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_company_page_is_under_the_company_when_one_is_known() {
        assert_eq!(
            company_page(Some("acme-corp"), "settings").unwrap().as_str(),
            "https://intern.kim/acme-corp/settings/"
        );
        assert_eq!(
            company_page(None, "settings").unwrap().as_str(),
            "https://intern.kim/settings/"
        );
        assert_eq!(
            company_page(Some("attendance"), "settings").unwrap().as_str(),
            "https://intern.kim/settings/"
        );
    }

    #[test]
    fn the_configured_window_opens_the_default_entry() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["app"]["windows"][0]["url"], DEFAULT_ENTRY_URL);
        assert_eq!(
            company_page(None, HOME_ROUTE).unwrap().as_str(),
            DEFAULT_ENTRY_URL
        );
    }

    #[test]
    fn leaves_non_default_configured_urls_alone() {
        let custom = WebviewUrl::External(Url::parse("https://intern.kim/auth/claim").unwrap());
        assert!(resolve_startup_url(&custom, Some("acme-corp")).is_none());
        let local = WebviewUrl::App("index.html".into());
        assert!(resolve_startup_url(&local, Some("acme-corp")).is_none());
    }

    #[test]
    fn classifies_intern_kim_and_external_urls_safely() {
        let company = Url::parse("https://intern.kim/acme/messenger?channel=1").unwrap();
        assert_eq!(
            classify_url(&company, false),
            UrlAction::Remember("acme".to_string())
        );

        for unprefixed in [DEFAULT_ENTRY_URL, "https://intern.kim/attendance/"] {
            let page = Url::parse(unprefixed).unwrap();
            assert_eq!(classify_url(&page, false), UrlAction::Ignore);
            assert_eq!(classify_url(&page, true), UrlAction::Forget);
        }

        let auth = Url::parse("https://intern.kim/auth/claim").unwrap();
        assert_eq!(classify_url(&auth, false), UrlAction::Forget);

        let auth_root = Url::parse("https://intern.kim/auth").unwrap();
        assert_eq!(classify_url(&auth_root, false), UrlAction::Forget);

        let start = Url::parse("https://intern.kim/start?returnTo=%2Fattendance%2F").unwrap();
        assert_eq!(classify_url(&start, false), UrlAction::Forget);

        let redirected = Url::parse("https://intern.kim/other-company/attendance/").unwrap();
        assert_eq!(
            classify_url(&redirected, false),
            UrlAction::Remember("other-company".to_string())
        );

        let external = Url::parse("https://accounts.google.com/acme/attendance/").unwrap();
        assert_eq!(classify_url(&external, true), UrlAction::Ignore);

        let insecure = Url::parse("http://intern.kim/acme/attendance/").unwrap();
        assert_eq!(classify_url(&insecure, true), UrlAction::Ignore);
    }

    #[test]
    fn persists_and_clears_slug_on_disk() {
        let dir = std::env::temp_dir().join(format!("internkim-startup-url-{}", std::process::id()));
        let path = dir.join(LAST_COMPANY_FILE);
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(read_saved_slug(&path), None);
        write_saved_slug(&path, "acme-team").unwrap();
        assert_eq!(read_saved_slug(&path).as_deref(), Some("acme-team"));

        fs::write(&path, "https://evil.example/").unwrap();
        assert_eq!(read_saved_slug(&path), None);

        remove_saved_slug(&path).unwrap();
        assert_eq!(read_saved_slug(&path), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remembers_a_company_in_the_file_found_at_startup() {
        let dir = std::env::temp_dir().join(format!("internkim-last-company-{}", std::process::id()));
        let file = dir.join(LAST_COMPANY_FILE);
        let _ = fs::remove_dir_all(&dir);

        let memory = LastCompanyMemory::read_from(Some(file.clone()));
        assert_eq!(memory.slug(), None);
        memory.persist(Some("acme-team".to_string()));
        assert_eq!(memory.slug().as_deref(), Some("acme-team"));

        let restarted = LastCompanyMemory::read_from(Some(file.clone()));
        assert_eq!(restarted.slug().as_deref(), Some("acme-team"));
        restarted.persist(None);
        assert_eq!(LastCompanyMemory::read_from(Some(file)).slug(), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
