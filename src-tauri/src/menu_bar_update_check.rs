use crate::{
    app_update_menu, language::Language, macos_window_lifecycle::show_main_window,
    menu_bar::Wording, menu_bar_update_check_native,
};
use serde::Deserialize;
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};
use tauri::{App, AppHandle, Emitter, Listener, Runtime};

pub const CHECK_REQUESTED_EVENT: &str = "menu-bar://update-check-requested";
pub const CHECK_EVENT: &str = "menu-bar://update-check";
const MAIN_WINDOW_LABEL: &str = "main";
const ANSWER_WAIT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Current,
    Available,
    Unreachable,
    Installing,
    Ready,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
struct Answer {
    outcome: Outcome,
    version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Finding {
    Current,
    Unreachable,
    NewVersion(Option<String>),
    Ready(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FollowUp {
    Nothing,
    Install,
    ShowWindow,
}

impl Finding {
    fn text(&self, wording: Wording) -> Option<String> {
        match self {
            Finding::Current => Some(wording.up_to_date.to_string()),
            Finding::Unreachable => Some(wording.could_not_check.to_string()),
            Finding::NewVersion(Some(version)) => {
                Some(format!("{} {version}", wording.new_version))
            }
            Finding::NewVersion(None) => None,
            Finding::Ready(version) => Some(format!("{version} {}", wording.installed)),
        }
    }

    fn follow_up(&self) -> FollowUp {
        match self {
            Finding::NewVersion(_) => FollowUp::Install,
            Finding::Ready(_) => FollowUp::ShowWindow,
            Finding::Current | Finding::Unreachable => FollowUp::Nothing,
        }
    }
}

#[derive(Debug)]
struct UpdateCheck {
    checking: Option<u64>,
    attempts: u64,
}

impl UpdateCheck {
    const fn idle() -> Self {
        Self {
            checking: None,
            attempts: 0,
        }
    }

    fn begin(&mut self) -> Option<u64> {
        if self.checking.is_some() {
            return None;
        }
        self.attempts += 1;
        self.checking = Some(self.attempts);
        self.checking
    }

    fn settle(&mut self) -> Option<u64> {
        self.checking.take()
    }

    fn time_out(&mut self, attempt: u64) -> bool {
        if self.checking != Some(attempt) {
            return false;
        }
        self.checking = None;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownAttempt {
    checking: Option<u64>,
}

impl ShownAttempt {
    pub const fn idle() -> Self {
        Self { checking: None }
    }

    pub fn is_checking(self) -> bool {
        self.checking.is_some()
    }

    pub fn checking(attempt: u64) -> Self {
        Self {
            checking: Some(attempt),
        }
    }

    pub fn found(self, attempt: u64) -> Option<Self> {
        if self.checking != Some(attempt) {
            return None;
        }
        Some(Self::idle())
    }
}

static UPDATE_CHECK: Mutex<UpdateCheck> = Mutex::new(UpdateCheck::idle());

fn update_check() -> MutexGuard<'static, UpdateCheck> {
    UPDATE_CHECK.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let Some(attempt) = update_check().begin() else {
        return;
    };
    let shown =
        app.run_on_main_thread(move || menu_bar_update_check_native::show_checking(attempt));
    if let Err(error) = shown {
        eprintln!("the menu bar did not show that it is checking for updates: {error}");
    }
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, CHECK_REQUESTED_EVENT, ()) {
        eprintln!("the page was not asked to check for updates from the menu bar: {error}");
    }
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(ANSWER_WAIT);
        if update_check().time_out(attempt) {
            show_finding(&app, attempt, Finding::Unreachable);
        }
    });
}

pub fn follow_the_page<R: Runtime>(app: &App<R>) {
    let handle = app.handle().clone();
    app.listen_any(CHECK_EVENT, move |event| {
        let answer = answer_in(event.payload());
        if answer.is_none() {
            eprintln!(
                "the page sent an update check the menu bar cannot read: {}",
                event.payload()
            );
        }
        let Some(attempt) = update_check().settle() else {
            return;
        };
        show_finding(&handle, attempt, finding_of(answer));
    });
}

fn show_finding<R: Runtime>(app: &AppHandle<R>, attempt: u64, finding: Finding) {
    let text = finding.text(Wording::of(Language::of_this_computer()));
    let shown =
        app.run_on_main_thread(move || menu_bar_update_check_native::show_finding(attempt, text));
    if let Err(error) = shown {
        eprintln!("the menu bar did not show what the update check found: {error}");
    }
    match finding.follow_up() {
        FollowUp::Install => app_update_menu::check_for_updates(app),
        FollowUp::ShowWindow => show_main_window(app),
        FollowUp::Nothing => {}
    }
}

fn answer_in(payload: &str) -> Option<Answer> {
    serde_json::from_str(payload).ok()
}

fn finding_of(answer: Option<Answer>) -> Finding {
    let Some(answer) = answer else {
        return Finding::Unreachable;
    };
    let version = answer
        .version
        .map(|version| version.trim().to_string())
        .filter(|version| !version.is_empty());
    match answer.outcome {
        Outcome::Current => Finding::Current,
        Outcome::Unreachable => Finding::Unreachable,
        Outcome::Available | Outcome::Installing => Finding::NewVersion(version),
        Outcome::Ready => version.map_or(Finding::Unreachable, Finding::Ready),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding_in(payload: &str) -> Finding {
        finding_of(answer_in(payload))
    }

    #[test]
    fn a_second_click_while_checking_starts_nothing() {
        let mut check = UpdateCheck::idle();
        assert_eq!(check.begin(), Some(1));
        assert_eq!(check.begin(), None);
        assert_eq!(check.settle(), Some(1));
        assert_eq!(check.begin(), Some(2));
    }

    #[test]
    fn an_answer_counts_once_and_only_while_checking() {
        let mut check = UpdateCheck::idle();
        assert_eq!(check.settle(), None);
        let attempt = check.begin().unwrap();
        assert_eq!(check.settle(), Some(attempt));
        assert_eq!(check.settle(), None);
        assert!(!check.time_out(attempt));
    }

    #[test]
    fn a_wait_from_an_earlier_click_does_not_end_a_later_one() {
        let mut check = UpdateCheck::idle();
        let earlier = check.begin().unwrap();
        assert_eq!(check.settle(), Some(earlier));
        let later = check.begin().unwrap();
        assert!(!check.time_out(earlier));
        assert!(check.time_out(later));
        assert_eq!(check.settle(), None);
    }

    #[test]
    fn a_finding_of_an_earlier_attempt_leaves_a_later_spinner_turning() {
        let shown = ShownAttempt::checking(2);
        assert_eq!(shown.found(1), None);
        assert!(shown.is_checking());
        let settled = shown.found(2).unwrap();
        assert!(!settled.is_checking());
        assert_eq!(settled.found(2), None);
        assert_eq!(ShownAttempt::idle().found(1), None);
    }

    #[test]
    fn reads_each_outcome_the_page_sends() {
        assert_eq!(
            finding_in(r#"{"outcome":"current","version":null}"#),
            Finding::Current
        );
        assert_eq!(
            finding_in(r#"{"outcome":"unreachable","version":null}"#),
            Finding::Unreachable
        );
        assert_eq!(
            finding_in(r#"{"outcome":"available","version":"0.0.13"}"#),
            Finding::NewVersion(Some("0.0.13".into()))
        );
        assert_eq!(
            finding_in(r#"{"outcome":"installing","version":" 0.0.13 "}"#),
            Finding::NewVersion(Some("0.0.13".into()))
        );
        assert_eq!(
            finding_in(r#"{"outcome":"available","version":""}"#),
            Finding::NewVersion(None)
        );
        assert_eq!(
            finding_in(r#"{"outcome":"ready","version":" 0.0.13 "}"#),
            Finding::Ready("0.0.13".into())
        );
    }

    #[test]
    fn a_ready_answer_without_a_version_counts_as_unreachable() {
        assert_eq!(
            finding_in(r#"{"outcome":"ready","version":"  "}"#),
            Finding::Unreachable
        );
        assert_eq!(
            finding_in(r#"{"outcome":"ready","version":null}"#),
            Finding::Unreachable
        );
        assert_eq!(finding_in(r#"{"outcome":"ready"}"#), Finding::Unreachable);
    }

    #[test]
    fn an_unreadable_answer_counts_as_unreachable() {
        assert_eq!(answer_in(r#"{"outcome":"later","version":null}"#), None);
        assert_eq!(answer_in("null"), None);
        assert_eq!(finding_in(r#"{"outcome":"later"}"#), Finding::Unreachable);
    }

    #[test]
    fn each_finding_reads_as_short_text() {
        let korean = Wording::of(Language::Ko);
        assert_eq!(
            Finding::Current.text(korean).as_deref(),
            Some("최신 버전이에요")
        );
        assert_eq!(
            Finding::Unreachable.text(korean).as_deref(),
            Some("확인하지 못했어요")
        );
        let english = Wording::of(Language::En);
        assert_eq!(
            Finding::NewVersion(Some("0.0.13".into()))
                .text(english)
                .as_deref(),
            Some("New version 0.0.13")
        );
        assert_eq!(Finding::NewVersion(None).text(english), None);
        assert_eq!(
            Finding::Ready("0.0.13".into()).text(english).as_deref(),
            Some("0.0.13 installed")
        );
        assert_eq!(
            Finding::Ready("0.0.13".into()).text(korean).as_deref(),
            Some("0.0.13 설치됨")
        );
    }

    #[test]
    fn only_a_new_version_installs_and_only_a_ready_one_shows_the_window() {
        assert_eq!(Finding::NewVersion(None).follow_up(), FollowUp::Install);
        assert_eq!(
            Finding::NewVersion(Some("0.0.13".into())).follow_up(),
            FollowUp::Install
        );
        assert_eq!(
            Finding::Ready("0.0.13".into()).follow_up(),
            FollowUp::ShowWindow
        );
        assert_eq!(Finding::Current.follow_up(), FollowUp::Nothing);
        assert_eq!(Finding::Unreachable.follow_up(), FollowUp::Nothing);
    }
}
