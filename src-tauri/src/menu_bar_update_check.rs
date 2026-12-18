use crate::{app_update_menu, language::Language, menu_bar::Wording, menu_bar_update_check_native};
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
        }
    }

    fn installs(&self) -> bool {
        matches!(self, Finding::NewVersion(_))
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

    fn settle(&mut self) -> bool {
        self.checking.take().is_some()
    }

    fn time_out(&mut self, attempt: u64) -> bool {
        if self.checking != Some(attempt) {
            return false;
        }
        self.checking = None;
        true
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
    let shown = app.run_on_main_thread(menu_bar_update_check_native::show_checking);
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
            show_finding(&app, Finding::Unreachable);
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
        if !update_check().settle() {
            return;
        }
        show_finding(&handle, finding_of(answer));
    });
}

fn show_finding<R: Runtime>(app: &AppHandle<R>, finding: Finding) {
    let text = finding.text(Wording::of(Language::of_this_computer()));
    let shown = app.run_on_main_thread(move || menu_bar_update_check_native::show_finding(text));
    if let Err(error) = shown {
        eprintln!("the menu bar did not show what the update check found: {error}");
    }
    if finding.installs() {
        app_update_menu::check_for_updates(app);
    }
}

fn answer_in(payload: &str) -> Option<Answer> {
    serde_json::from_str(payload).ok()
}

fn finding_of(answer: Option<Answer>) -> Finding {
    let Some(answer) = answer else {
        return Finding::Unreachable;
    };
    match answer.outcome {
        Outcome::Current => Finding::Current,
        Outcome::Unreachable => Finding::Unreachable,
        Outcome::Available | Outcome::Installing => {
            let version = answer
                .version
                .map(|version| version.trim().to_string())
                .filter(|version| !version.is_empty());
            Finding::NewVersion(version)
        }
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
        assert!(check.settle());
        assert_eq!(check.begin(), Some(2));
    }

    #[test]
    fn an_answer_counts_once_and_only_while_checking() {
        let mut check = UpdateCheck::idle();
        assert!(!check.settle());
        let attempt = check.begin().unwrap();
        assert!(check.settle());
        assert!(!check.settle());
        assert!(!check.time_out(attempt));
    }

    #[test]
    fn a_wait_from_an_earlier_click_does_not_end_a_later_one() {
        let mut check = UpdateCheck::idle();
        let earlier = check.begin().unwrap();
        assert!(check.settle());
        let later = check.begin().unwrap();
        assert!(!check.time_out(earlier));
        assert!(check.time_out(later));
        assert!(!check.settle());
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
    }

    #[test]
    fn only_a_new_version_goes_on_to_install() {
        assert!(Finding::NewVersion(None).installs());
        assert!(Finding::NewVersion(Some("0.0.13".into())).installs());
        assert!(!Finding::Current.installs());
        assert!(!Finding::Unreachable.installs());
    }
}
