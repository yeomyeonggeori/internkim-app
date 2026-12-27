mod capabilities;
mod commands;
mod consent;
mod handoff;
#[cfg(target_os = "macos")]
mod macos_helper;
mod needed_work;
mod shell;
mod sidecar;
mod station;
#[cfg(not(target_os = "macos"))]
mod tray;
mod visible_cursor;

use consent::{Consent, Language};
use serde::Serialize;
use sidecar::{Answer, Sidecar};
use station::{Station, StationProgram};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tauri::{
    plugin::{Builder, TauriPlugin},
    AppHandle, Emitter, Manager, RunEvent, Runtime, State, WebviewWindow,
};
use visible_cursor::{CursorLook, VisibleCursor};

pub use handoff::{HeldHandoff, HELD_EVENT, RELEASED_EVENT};

pub const CHANGED_EVENT: &str = "desktop-control://changed";
const RUN_LIMIT: Duration = Duration::from_secs(110);
const PERMISSIONS_LIMIT: Duration = Duration::from_secs(15);
const BROWSERS_DIRECTORY: &str = "browsers";
const DESKTOP_FIELD: &str = "desktop";

struct DesktopControl {
    consent: Mutex<Consent>,
    turn: tokio::sync::Mutex<()>,
    cursor: VisibleCursor,
    macos_helper: Arc<tokio::sync::OnceCell<Option<PathBuf>>>,
    local_data_dir: Option<PathBuf>,
    station: Option<Station>,
}

impl DesktopControl {
    async fn sidecar(&self) -> Sidecar<'_> {
        let helper = resolve_macos_helper(&self.macos_helper, self.local_data_dir.clone()).await;
        Sidecar {
            macos_helper: helper.as_deref(),
            session: None,
        }
    }

    async fn cursor_session(&self) -> Option<String> {
        let sidecar = self.sidecar().await;
        self.cursor.session(sidecar, self.cursor_look()).await
    }

    async fn redraw_its_cursor(&self) {
        let sidecar = self.sidecar().await;
        self.cursor.redraw(sidecar, self.cursor_look()).await;
    }

    fn cursor_look(&self) -> CursorLook<'_> {
        let consent = self.consent();
        CursorLook {
            language: consent.language,
            image_directory: self.local_data_dir.as_deref(),
            is_hidden: consent.is_cursor_hidden,
        }
    }

    async fn naming_its_session(&self, mut work: serde_json::Value) -> serde_json::Value {
        let session = serde_json::json!({
            "name": self.cursor_session().await,
            "macosHelperPath": self.sidecar().await.macos_helper,
        });
        if let Some(fields) = work.as_object_mut() {
            fields.insert(DESKTOP_FIELD.to_string(), session);
        }
        work
    }

    async fn let_go(&self) {
        self.cursor.end(self.sidecar().await).await;
        if let Some(station) = &self.station {
            station.stop().await;
        }
    }

    fn consent(&self) -> Consent {
        *self.consent.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn remember(&self, consent: Consent) {
        *self.consent.lock().unwrap_or_else(PoisonError::into_inner) = consent;
    }
}

#[derive(Serialize)]
struct ControlState {
    is_allowed: bool,
    permissions: Option<serde_json::Value>,
    runs: Vec<&'static str>,
}

#[derive(Serialize, Clone)]
struct Changed {
    is_allowed: bool,
}

#[tauri::command]
async fn state<R: Runtime>(app: AppHandle<R>) -> Result<ControlState, String> {
    Ok(state_of(&app).await)
}

#[tauri::command]
async fn allow<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    language: Option<Language>,
) -> Result<ControlState, String> {
    ask_and_remember(&app, &window, language.unwrap_or_default()).await?;
    Ok(state_of(&app).await)
}

#[tauri::command]
async fn ask_once<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    language: Option<Language>,
) -> Result<ControlState, String> {
    if app.state::<DesktopControl>().consent().is_undecided() {
        ask_and_remember(&app, &window, language.unwrap_or_default()).await?;
    }
    Ok(state_of(&app).await)
}

async fn ask_and_remember<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    language: Language,
) -> Result<(), String> {
    let is_allowed = consent::ask(window, language).await;
    let consent = app
        .state::<DesktopControl>()
        .consent()
        .answered(is_allowed, language);
    consent::write(app, consent)?;
    apply(app, consent);
    Ok(())
}

#[tauri::command]
async fn disallow<R: Runtime>(app: AppHandle<R>) -> Result<ControlState, String> {
    stop_and_remember(&app)?;
    Ok(state_of(&app).await)
}

#[tauri::command]
async fn run(
    control: State<'_, DesktopControl>,
    program: Option<String>,
    arguments: Vec<String>,
    text: Option<String>,
) -> Result<Answer, String> {
    let _turn = control.turn.lock().await;
    let program = program.unwrap_or_else(|| commands::DEFAULT_PROGRAM.to_string());
    let session = if control.consent().is_allowed {
        control.cursor_session().await
    } else {
        None
    };
    Ok(run_if_allowed(
        &control,
        session.as_deref(),
        &program,
        arguments,
        text,
        RUN_LIMIT,
    )
    .await)
}

#[tauri::command]
async fn answer<R: Runtime>(
    app: AppHandle<R>,
    control: State<'_, DesktopControl>,
    needs: String,
    work: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let works_the_desktop = needs == capabilities::DESKTOP_STATION;
    let _turn = if works_the_desktop {
        Some(control.turn.lock().await)
    } else {
        None
    };
    let is_allowed = control.consent().is_allowed;
    let work = if works_the_desktop && is_allowed {
        control.naming_its_session(work).await
    } else {
        work
    };
    let answered = needed_work::answer(is_allowed, control.station.as_ref(), &needs, &work).await;
    if let Ok(answer) = &answered {
        handoff::tell(&app, &work, answer);
    }
    answered
}

#[tauri::command]
async fn open_permission_guide(control: State<'_, DesktopControl>) -> Result<Answer, String> {
    let arguments = vec!["permissions".to_string(), "--guide".to_string()];
    Ok(run_if_allowed(
        &control,
        None,
        commands::DEFAULT_PROGRAM,
        arguments,
        None,
        PERMISSIONS_LIMIT,
    )
    .await)
}

async fn run_if_allowed(
    control: &DesktopControl,
    session: Option<&str>,
    program: &str,
    arguments: Vec<String>,
    text: Option<String>,
    limit: Duration,
) -> Answer {
    let is_allowed = control.consent().is_allowed;
    if let Some(refusal) =
        commands::refusal_of(&commands::COMMANDS, is_allowed, program, &arguments)
    {
        return Answer::refusal(refusal);
    }
    control
        .sidecar()
        .await
        .within(session)
        .run(program, &arguments, text, limit)
        .await
}

async fn state_of<R: Runtime>(app: &AppHandle<R>) -> ControlState {
    let control = app.state::<DesktopControl>();
    let is_allowed = control.consent().is_allowed;
    let permissions = if is_allowed {
        permissions_of(&control).await
    } else {
        None
    };
    ControlState {
        is_allowed,
        permissions,
        runs: capabilities::announced(control.station.as_ref()),
    }
}

async fn permissions_of(control: &DesktopControl) -> Option<serde_json::Value> {
    let arguments = vec!["permissions".to_string()];
    let Answer::Output {
        output: printed, ..
    } = run_if_allowed(
        control,
        None,
        commands::DEFAULT_PROGRAM,
        arguments,
        None,
        PERMISSIONS_LIMIT,
    )
    .await
    else {
        return None;
    };
    serde_json::from_str(printed.trim()).ok()
}

pub fn is_allowed<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.try_state::<DesktopControl>()
        .is_some_and(|control| control.consent().is_allowed)
}

pub fn ask<R: Runtime>(app: &AppHandle<R>, window: WebviewWindow<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let language = app.state::<DesktopControl>().consent().language;
        if let Err(error) = ask_and_remember(&app, &window, language).await {
            eprintln!("desktop control was decided but not saved: {error}");
        }
    });
}

pub fn stop<R: Runtime>(app: &AppHandle<R>) {
    if let Err(error) = stop_and_remember(app) {
        eprintln!("desktop control stopped for this session but was not saved: {error}");
    }
}

pub fn is_cursor_hidden<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.try_state::<DesktopControl>()
        .is_some_and(|control| control.consent().is_cursor_hidden)
}

pub fn toggle_cursor<R: Runtime>(app: &AppHandle<R>) {
    let consent = app
        .state::<DesktopControl>()
        .consent()
        .with_its_cursor_toggled();
    apply(app, consent);
    if let Err(error) = consent::write(app, consent) {
        eprintln!("the agent's cursor changed for this session but was not saved: {error}");
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        app.state::<DesktopControl>().redraw_its_cursor().await;
    });
}

fn stop_and_remember<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let current = app.state::<DesktopControl>().consent();
    let consent = current.answered(false, current.language);
    apply(app, consent);
    consent::write(app, consent)
}

fn apply<R: Runtime>(app: &AppHandle<R>, consent: Consent) {
    app.state::<DesktopControl>().remember(consent);
    show_tray(app, consent);
    if !consent.is_allowed {
        let_go_of_this_computer(app);
    }
    if let Err(error) = app.emit(
        CHANGED_EVENT,
        Changed {
            is_allowed: consent.is_allowed,
        },
    ) {
        eprintln!("the window was not told desktop control changed: {error}");
    }
}

fn let_go_of_this_computer<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { app.state::<DesktopControl>().let_go().await });
}

#[cfg(target_os = "macos")]
fn show_tray<R: Runtime>(_app: &AppHandle<R>, _consent: Consent) {}

#[cfg(not(target_os = "macos"))]
fn show_tray<R: Runtime>(app: &AppHandle<R>, consent: Consent) {
    if !consent.is_allowed {
        return tray::hide(app);
    }
    if let Err(error) = tray::show(app, consent.language) {
        eprintln!("the desktop control tray icon did not appear: {error}");
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("desktop-control")
        .invoke_handler(tauri::generate_handler![
            state,
            allow,
            ask_once,
            disallow,
            run,
            answer,
            open_permission_guide
        ])
        .setup(|app, _api| {
            let consent = consent::read(app);
            let local_data_dir = app.path().app_local_data_dir().ok();
            let macos_helper = Arc::new(tokio::sync::OnceCell::new());
            #[cfg(target_os = "macos")]
            {
                let cell = Arc::clone(&macos_helper);
                let data_dir = local_data_dir.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = resolve_macos_helper(&cell, data_dir).await;
                });
            }
            app.manage(DesktopControl {
                consent: Mutex::new(consent),
                turn: tokio::sync::Mutex::new(()),
                cursor: VisibleCursor::default(),
                macos_helper,
                local_data_dir,
                station: bundled_station(app),
            });
            show_tray(app, consent);
            Ok(())
        })
        .on_event(|app, event| {
            if let RunEvent::Exit = event {
                tauri::async_runtime::block_on(app.state::<DesktopControl>().let_go());
            }
        })
        .build()
}

fn bundled_station<R: Runtime>(app: &AppHandle<R>) -> Option<Station> {
    let directory = sidecar::application_directory().ok()?;
    let browsers = app.path().app_data_dir().ok()?.join(BROWSERS_DIRECTORY);
    Some(Station::new(StationProgram::bundled(&directory, browsers)))
}

async fn resolve_macos_helper(
    cell: &tokio::sync::OnceCell<Option<PathBuf>>,
    local_data_dir: Option<PathBuf>,
) -> &Option<PathBuf> {
    cell.get_or_init(|| async move {
        #[cfg(target_os = "macos")]
        {
            tauri::async_runtime::spawn_blocking(move || macos_helper_of(local_data_dir))
                .await
                .unwrap_or_default()
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = local_data_dir;
            None
        }
    })
    .await
}

#[cfg(target_os = "macos")]
fn macos_helper_of(local_data_dir: Option<PathBuf>) -> Option<PathBuf> {
    let bundled = sidecar::application_directory()
        .ok()?
        .join(macos_helper::NAME);
    let placed = local_data_dir
        .ok_or_else(|| std::io::Error::other("app local data directory is unavailable"))
        .and_then(|directory| macos_helper::place(&bundled, &directory.join("agent-desktop")));
    match placed {
        Ok(helper) => Some(helper),
        Err(error) => {
            eprintln!("the clipboard helper was not copied out of the app bundle, so agent-desktop will refuse clipboard commands: {error}");
            Some(bundled)
        }
    }
}
