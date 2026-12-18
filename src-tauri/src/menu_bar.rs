use crate::{
    app_update_menu,
    language::Language,
    macos_window_lifecycle::show_main_window,
    menu_bar_icon, menu_bar_native, menu_bar_sections, menu_bar_update_check, startup_url,
    voice_composer::{
        ask_report_in, AnswerPlace, Ask, ComposerWording, ASK_EVENT, ASK_STATE_EVENT,
        OPEN_ANSWER_EVENT,
    },
    voice_composer_native,
};
use serde::{Deserialize, Serialize};
use tauri::{App, AppHandle, Emitter, Listener, Manager, Runtime};

pub const STATE_REQUESTED_EVENT: &str = "menu-bar://state-requested";
pub const STATE_EVENT: &str = "menu-bar://state";
pub const CLOCK_EVENT: &str = "menu-bar://clock";
const APP_LABEL: &str = "Intern Kim";
const HOST_LABEL: &str = "host";
const MAIN_WINDOW_LABEL: &str = "main";
const SETTINGS_ROUTE: &str = "settings";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    OpenApp,
    ToggleDesktopControl,
    CheckForUpdates,
    CheckForUpdatesInMenu,
    OpenSettings,
    Quit,
    ClockOut,
    ClockIn {
        location_id: String,
        asks_first: bool,
    },
    OpenSection(menu_bar_sections::OpenRequest),
    StopRun(menu_bar_sections::StopRequest),
}

#[derive(Clone, Copy)]
pub struct Wording {
    pub name: &'static str,
    pub computer_use_on: &'static str,
    pub computer_use_off: &'static str,
    pub open: &'static str,
    pub turn_off_computer_use: &'static str,
    pub turn_on_computer_use: &'static str,
    pub clock_in: &'static str,
    pub clock_out: &'static str,
    pub move_location: &'static str,
    pub check_for_updates: &'static str,
    pub up_to_date: &'static str,
    pub could_not_check: &'static str,
    pub new_version: &'static str,
    pub installed: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
    pub copy: &'static str,
    pub composer: ComposerWording,
}

impl Wording {
    pub fn of(language: Language) -> Self {
        match language {
            Language::Ko => Self {
                name: "김인턴",
                computer_use_on: "컴퓨터 사용 켜짐",
                computer_use_off: "컴퓨터 사용 꺼짐",
                open: "김인턴 열기",
                turn_off_computer_use: "컴퓨터 사용 끄기",
                turn_on_computer_use: "컴퓨터 사용 켜기…",
                clock_in: "출근",
                clock_out: "퇴근",
                move_location: "근무지 이동",
                check_for_updates: "업데이트 확인…",
                up_to_date: "최신 버전이에요",
                could_not_check: "확인하지 못했어요",
                new_version: "새 버전",
                installed: "설치됨",
                settings: "설정…",
                quit: "Intern Kim 종료",
                copy: "복사",
                composer: ComposerWording {
                    placeholder: "김인턴에게 물어보기",
                    transcribing: "받아쓰는 중",
                    retry: "다시",
                    not_heard: "못 알아들었어요",
                    not_sent: "보내지 못했어요",
                    no_answer: "답이 오지 않았어요",
                    page_silent: "앱이 응답하지 않아요",
                    no_microphone: "마이크를 쓸 수 없어요",
                },
            },
            Language::En => Self {
                name: "Intern Kim",
                computer_use_on: "Computer use on",
                computer_use_off: "Computer use off",
                open: "Open Intern Kim",
                turn_off_computer_use: "Turn Off Computer Use",
                turn_on_computer_use: "Turn On Computer Use…",
                clock_in: "Clock In",
                clock_out: "Clock Out",
                move_location: "Change Work Location",
                check_for_updates: "Check for Updates…",
                up_to_date: "Up to date",
                could_not_check: "Couldn't check",
                new_version: "New version",
                installed: "installed",
                settings: "Settings…",
                quit: "Quit Intern Kim",
                copy: "Copy",
                composer: ComposerWording {
                    placeholder: "Ask Intern Kim",
                    transcribing: "Transcribing",
                    retry: "Retry",
                    not_heard: "Couldn't hear that",
                    not_sent: "Couldn't send",
                    no_answer: "No answer came",
                    page_silent: "The app didn't respond",
                    no_microphone: "Can't use the microphone",
                },
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub label: &'static str,
    pub number: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockKind {
    ClockIn,
    ClockOut,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Location {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attendance {
    pub next_kind: ClockKind,
    pub locations: Vec<Location>,
    pub asks_first: bool,
    #[serde(default)]
    pub worked_seconds: Option<u64>,
    #[serde(default, rename = "currentLocationID")]
    pub current_location_id: Option<String>,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageState {
    host_version: Option<String>,
    attendance: Option<Attendance>,
    #[serde(default)]
    speech_readiness: Option<f64>,
    #[serde(default)]
    takes_asks: bool,
}

#[derive(Serialize, Clone)]
struct ClockRequest<'a> {
    kind: &'a str,
    #[serde(rename = "locationID")]
    location_id: &'a str,
}

pub fn install<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    let wording = Wording::of(Language::of_this_computer());
    let app_version = app.package_info().version.to_string();
    let is_allowed = tauri_plugin_desktop_control::is_allowed(app.handle());
    let handle = app.handle().clone();
    let asking = app.handle().clone();
    let asking_the_agent = app.handle().clone();
    let opening_the_answer = app.handle().clone();
    menu_bar_native::install(
        wording,
        versions_of(&app_version, None),
        is_allowed,
        move |action| perform(&handle, action),
        move || ask_the_page_for_its_state(&asking),
        move |ask| hand_the_page(&asking_the_agent, ask),
        move |answer| open_the_answer(&opening_the_answer, answer),
    );
    follow_desktop_control(app);
    follow_the_page(app, app_version);
    menu_bar_sections::follow_the_page(app);
    menu_bar_icon::follow_the_page(app);
    menu_bar_update_check::follow_the_page(app);
    follow_the_answer(app);
    Ok(())
}

fn follow_desktop_control<R: Runtime>(app: &App<R>) {
    let handle = app.handle().clone();
    app.listen_any(tauri_plugin_desktop_control::CHANGED_EVENT, move |_| {
        let is_allowed = tauri_plugin_desktop_control::is_allowed(&handle);
        let shown = handle.run_on_main_thread(move || menu_bar_native::show_allowed(is_allowed));
        if let Err(error) = shown {
            eprintln!("the menu bar kept an old desktop control state: {error}");
        }
    });
}

fn follow_the_page<R: Runtime>(app: &App<R>, app_version: String) {
    let handle = app.handle().clone();
    app.listen_any(STATE_EVENT, move |event| {
        let Some(state) = page_state_in(event.payload()) else {
            return eprintln!(
                "the page sent a state the menu bar cannot read: {}",
                event.payload()
            );
        };
        let versions = versions_of(&app_version, state.host_version);
        let attendance = state.attendance;
        let speech_readiness = state.speech_readiness;
        let takes_asks = state.takes_asks;
        let shown = handle.run_on_main_thread(move || {
            menu_bar_native::show_versions(versions);
            menu_bar_native::show_attendance(attendance);
            voice_composer_native::show_page(takes_asks, speech_readiness);
        });
        if let Err(error) = shown {
            eprintln!("the menu bar kept an old page state: {error}");
        }
    });
}

fn follow_the_answer<R: Runtime>(app: &App<R>) {
    let handle = app.handle().clone();
    app.listen_any(ASK_STATE_EVENT, move |event| {
        let Some(report) = ask_report_in(event.payload()) else {
            return eprintln!(
                "the page sent an answer state the app cannot read: {}",
                event.payload()
            );
        };
        let shown = handle.run_on_main_thread(move || voice_composer_native::show_report(report));
        if let Err(error) = shown {
            eprintln!("the voice composer kept an old answer state: {error}");
        }
    });
}

fn open_the_answer<R: Runtime>(app: &AppHandle<R>, answer: AnswerPlace) {
    show_main_window(app);
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, OPEN_ANSWER_EVENT, answer) {
        eprintln!("the page was not asked to open the answer: {error}");
    }
}

fn hand_the_page<R: Runtime>(app: &AppHandle<R>, ask: Ask) {
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, ASK_EVENT, ask) {
        eprintln!("the page was not handed what was asked: {error}");
    }
}

fn ask_the_page_for_its_state<R: Runtime>(app: &AppHandle<R>) {
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, STATE_REQUESTED_EVENT, ()) {
        eprintln!("the page was not asked for the menu bar state: {error}");
    }
}

fn page_state_in(payload: &str) -> Option<PageState> {
    let state: PageState = serde_json::from_str(payload).ok()?;
    let host_version = state
        .host_version
        .map(|version| version.trim().to_string())
        .filter(|version| !version.is_empty());
    Some(PageState {
        host_version,
        ..state
    })
}

fn versions_of(app_version: &str, host_version: Option<String>) -> Vec<Version> {
    let app = Version {
        label: APP_LABEL,
        number: app_version.to_string(),
    };
    let host = host_version.map(|number| Version {
        label: HOST_LABEL,
        number,
    });
    std::iter::once(app).chain(host).collect()
}

pub fn versions_text(versions: &[Version]) -> String {
    versions
        .iter()
        .map(|version| format!("{} {}", version.label, version.number))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn worked_text(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours == 0 {
        return format!("{minutes}:{seconds:02}");
    }
    format!("{hours}:{minutes:02}:{seconds:02}")
}

fn perform<R: Runtime>(app: &AppHandle<R>, action: Action) {
    match action {
        Action::OpenApp => show_main_window(app),
        Action::ToggleDesktopControl => toggle_desktop_control(app),
        Action::CheckForUpdates => app_update_menu::check_for_updates(app),
        Action::CheckForUpdatesInMenu => menu_bar_update_check::start(app),
        Action::OpenSettings => open_settings(app),
        Action::Quit => app.exit(0),
        Action::ClockOut => ask_the_page_to_clock(app, "clock_out", ""),
        Action::ClockIn {
            location_id,
            asks_first,
        } => {
            if asks_first {
                show_main_window(app);
            }
            ask_the_page_to_clock(app, "clock_in", &location_id);
        }
        Action::OpenSection(request) => menu_bar_sections::open(app, request),
        Action::StopRun(request) => menu_bar_sections::stop(app, request),
    }
}

fn ask_the_page_to_clock<R: Runtime>(app: &AppHandle<R>, kind: &str, location_id: &str) {
    let request = ClockRequest { kind, location_id };
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, CLOCK_EVENT, request) {
        eprintln!("the page was not asked to record {kind}: {error}");
    }
}

fn toggle_desktop_control<R: Runtime>(app: &AppHandle<R>) {
    if tauri_plugin_desktop_control::is_allowed(app) {
        return tauri_plugin_desktop_control::stop(app);
    }
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    show_main_window(app);
    tauri_plugin_desktop_control::ask(app, window);
}

fn open_settings<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    let Some(url) = startup_url::company_page_url(app, SETTINGS_ROUTE) else {
        return;
    };
    if let Err(error) = window.navigate(url) {
        eprintln!("the settings page did not open: {error}");
    }
    show_main_window(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_row_appears_once_the_page_has_sent_a_version() {
        let app = Version {
            label: APP_LABEL,
            number: "1.2.3".to_string(),
        };
        let host = Version {
            label: HOST_LABEL,
            number: "0.0.2+3".to_string(),
        };
        assert_eq!(versions_of("1.2.3", None), vec![app.clone()]);
        assert_eq!(
            versions_of("1.2.3", Some("0.0.2+3".to_string())),
            vec![app, host]
        );
    }

    #[test]
    fn reads_the_state_the_page_sends() {
        let state = page_state_in(
            r#"{"hostVersion":"0.0.2+3","attendance":{"nextKind":"clock_in","locations":[{"id":"office","name":"Office"}],"asksFirst":false}}"#,
        )
        .unwrap();
        assert_eq!(state.host_version.as_deref(), Some("0.0.2+3"));
        let attendance = state.attendance.unwrap();
        assert_eq!(attendance.next_kind, ClockKind::ClockIn);
        assert_eq!(attendance.worked_seconds, None);
        assert_eq!(attendance.current_location_id, None);
        assert_eq!(attendance.locations[0].name, "Office");
    }

    #[test]
    fn reads_the_place_a_person_is_clocked_in_at() {
        let state = page_state_in(
            r#"{"attendance":{"nextKind":"clock_out","locations":[],"asksFirst":false,"currentLocationID":"office"}}"#,
        )
        .unwrap();
        assert_eq!(
            state.attendance.unwrap().current_location_id.as_deref(),
            Some("office")
        );
    }

    #[test]
    fn copied_versions_name_each_part_on_its_own_line() {
        assert_eq!(
            versions_text(&versions_of("1.2.3", Some("0.0.112+47".to_string()))),
            "Intern Kim 1.2.3\nhost 0.0.112+47"
        );
    }

    #[test]
    fn only_a_page_that_says_so_takes_asks() {
        let older_page = page_state_in(r#"{"hostVersion":null,"attendance":null}"#).unwrap();
        assert!(!older_page.takes_asks);
        let page = page_state_in(
            r#"{"hostVersion":null,"attendance":null,"speechReadiness":null,"takesAsks":true}"#,
        )
        .unwrap();
        assert!(page.takes_asks);
    }

    #[test]
    fn a_page_that_knows_nothing_yet_hides_the_host_and_the_clock() {
        let state = page_state_in(r#"{"hostVersion":"  ","attendance":null}"#).unwrap();
        assert_eq!(
            state,
            PageState {
                host_version: None,
                attendance: None,
                speech_readiness: None,
                takes_asks: false
            }
        );
        assert!(page_state_in(
            r#"{"attendance":{"nextKind":"lunch","locations":[],"asksFirst":false}}"#
        )
        .is_none());
    }

    #[test]
    fn worked_time_reads_as_a_stopwatch() {
        assert_eq!(worked_text(0), "0:00");
        assert_eq!(worked_text(42), "0:42");
        assert_eq!(worked_text(2 * 60 + 30), "2:30");
        assert_eq!(worked_text(59 * 60 + 59), "59:59");
        assert_eq!(worked_text(3600), "1:00:00");
        assert_eq!(worked_text(3 * 3600 + 42 * 60 + 15), "3:42:15");
        assert_eq!(worked_text(25 * 3600), "25:00:00");
    }

    #[test]
    fn a_clock_request_carries_the_names_the_page_reads() {
        let request = ClockRequest {
            kind: "clock_in",
            location_id: "office",
        };
        assert_eq!(
            serde_json::to_string(&request).unwrap(),
            r#"{"kind":"clock_in","locationID":"office"}"#
        );
    }
}
