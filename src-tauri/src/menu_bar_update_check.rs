use crate::{language::Language, menu_bar::Wording, menu_bar_native};
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use serde::Deserialize;
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};
use tauri::{App, AppHandle, Emitter, Listener, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

pub const CHECK_REQUESTED_EVENT: &str = "menu-bar://update-check-requested";
pub const CHECK_EVENT: &str = "menu-bar://update-check";
pub const INSTALL_REQUESTED_EVENT: &str = "menu-bar://update-install-requested";
pub const INSTALL_EVENT: &str = "menu-bar://update-install";
const MAIN_WINDOW_LABEL: &str = "main";
const CHECK_WAIT: Duration = Duration::from_secs(10);
const INSTALL_WAIT: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CheckOutcome {
    Current,
    Available,
    Unreachable,
    Installing,
    Ready,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
struct CheckAnswer {
    outcome: CheckOutcome,
    version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum InstallOutcome {
    Installed,
    Failed,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
struct InstallAnswer {
    outcome: InstallOutcome,
    version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Dialog {
    UpToDate,
    CouldNotCheck,
    Offer(String),
    AlreadyDownloading,
    Restart(String),
    InstallFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    Checking(u64),
    Installing(u64),
}

#[derive(Debug)]
struct UpdateCheck {
    stage: Stage,
    attempts: u64,
}

impl UpdateCheck {
    const fn idle() -> Self {
        Self {
            stage: Stage::Idle,
            attempts: 0,
        }
    }

    fn begin(&mut self, stage_of: fn(u64) -> Stage) -> Option<u64> {
        if self.stage != Stage::Idle {
            return None;
        }
        self.attempts += 1;
        self.stage = stage_of(self.attempts);
        Some(self.attempts)
    }

    fn settle(&mut self, is_awaited: fn(Stage) -> bool) -> bool {
        if !is_awaited(self.stage) {
            return false;
        }
        self.stage = Stage::Idle;
        true
    }

    fn time_out(&mut self, attempt: u64) -> bool {
        let is_this_attempt = matches!(
            self.stage,
            Stage::Checking(waiting) | Stage::Installing(waiting) if waiting == attempt
        );
        if is_this_attempt {
            self.stage = Stage::Idle;
        }
        is_this_attempt
    }
}

static UPDATE_CHECK: Mutex<UpdateCheck> = Mutex::new(UpdateCheck::idle());

fn update_check() -> MutexGuard<'static, UpdateCheck> {
    UPDATE_CHECK.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Copy)]
struct UpdateWording {
    checking: &'static str,
    downloading: &'static str,
    up_to_date: &'static str,
    up_to_date_detail: &'static str,
    could_not_check: &'static str,
    could_not_check_detail: &'static str,
    offer: &'static str,
    offer_detail: &'static str,
    update: &'static str,
    already_downloading: &'static str,
    already_downloading_detail: &'static str,
    restart_title: &'static str,
    restart_detail: &'static str,
    restart: &'static str,
    install_failed: &'static str,
    install_failed_detail: &'static str,
    later: &'static str,
    acknowledge: &'static str,
}

impl UpdateWording {
    fn of(language: Language) -> Self {
        match language {
            Language::Ko => Self {
                checking: "업데이트 확인 중…",
                downloading: "업데이트 받는 중…",
                up_to_date: "최신 버전이에요",
                up_to_date_detail: "지금 쓰는 {current} 버전이 가장 최신이에요.",
                could_not_check: "업데이트를 확인하지 못했어요",
                could_not_check_detail: "인터넷 연결을 확인한 뒤 다시 시도해 주세요.",
                offer: "새 버전이 나왔어요",
                offer_detail: "{new} 버전을 설치할 수 있어요. 지금은 {current} 버전을 쓰고 있어요.",
                update: "업데이트",
                already_downloading: "업데이트를 받고 있어요",
                already_downloading_detail: "다 받으면 다시 시작하라고 알려 드릴게요.",
                restart_title: "업데이트를 설치했어요",
                restart_detail: "다시 시작하면 {new} 버전이 적용돼요.",
                restart: "다시 시작",
                install_failed: "업데이트하지 못했어요",
                install_failed_detail: "잠시 후 다시 시도해 주세요.",
                later: "나중에",
                acknowledge: "확인",
            },
            Language::En => Self {
                checking: "Checking for Updates…",
                downloading: "Downloading Update…",
                up_to_date: "You're up to date",
                up_to_date_detail: "Intern Kim {current} is the newest version.",
                could_not_check: "Couldn't check for updates",
                could_not_check_detail: "Check your internet connection and try again.",
                offer: "A new version is available",
                offer_detail: "Intern Kim {new} is ready to install. You have {current}.",
                update: "Update",
                already_downloading: "Downloading the update",
                already_downloading_detail: "You'll be asked to restart when it's ready.",
                restart_title: "Update installed",
                restart_detail: "Restart Intern Kim to use {new}.",
                restart: "Restart",
                install_failed: "Couldn't install the update",
                install_failed_detail: "Try again in a moment.",
                later: "Later",
                acknowledge: "OK",
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Message {
    title: String,
    detail: String,
    confirm: &'static str,
    decline: Option<&'static str>,
}

impl Message {
    fn of(dialog: &Dialog, current: &str, wording: UpdateWording) -> Self {
        let filled = |template: &str, new: &str| {
            template.replace("{current}", current).replace("{new}", new)
        };
        let told = |title: &str, detail: String| Self {
            title: title.to_string(),
            detail,
            confirm: wording.acknowledge,
            decline: None,
        };
        let asked = |title: &str, detail: String, confirm| Self {
            title: title.to_string(),
            detail,
            confirm,
            decline: Some(wording.later),
        };
        match dialog {
            Dialog::UpToDate => told(wording.up_to_date, filled(wording.up_to_date_detail, "")),
            Dialog::CouldNotCheck => told(
                wording.could_not_check,
                wording.could_not_check_detail.to_string(),
            ),
            Dialog::Offer(new) => asked(
                wording.offer,
                filled(wording.offer_detail, new),
                wording.update,
            ),
            Dialog::AlreadyDownloading => told(
                wording.already_downloading,
                wording.already_downloading_detail.to_string(),
            ),
            Dialog::Restart(new) => asked(
                wording.restart_title,
                filled(wording.restart_detail, new),
                wording.restart,
            ),
            Dialog::InstallFailed => told(
                wording.install_failed,
                wording.install_failed_detail.to_string(),
            ),
        }
    }
}

pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let Some(attempt) = update_check().begin(Stage::Checking) else {
        return bring_to_front(app);
    };
    show_busy(app, |wording| wording.checking);
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, CHECK_REQUESTED_EVENT, ()) {
        eprintln!("the page was not asked to check for updates: {error}");
    }
    give_up_after(app, attempt, CHECK_WAIT, Dialog::CouldNotCheck);
}

pub fn follow_the_page<R: Runtime>(app: &App<R>) {
    let checking = app.handle().clone();
    app.listen_any(CHECK_EVENT, move |event| {
        if !update_check().settle(|stage| matches!(stage, Stage::Checking(_))) {
            return;
        }
        show_idle(&checking);
        present(&checking, dialog_of_check(check_answer_in(event.payload())));
    });
    let installing = app.handle().clone();
    app.listen_any(INSTALL_EVENT, move |event| {
        if !update_check().settle(|stage| matches!(stage, Stage::Installing(_))) {
            return;
        }
        show_idle(&installing);
        present(
            &installing,
            dialog_of_install(install_answer_in(event.payload())),
        );
    });
}

fn install<R: Runtime>(app: &AppHandle<R>) {
    let Some(attempt) = update_check().begin(Stage::Installing) else {
        return;
    };
    show_busy(app, |wording| wording.downloading);
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, INSTALL_REQUESTED_EVENT, ()) {
        eprintln!("the page was not asked to install the update: {error}");
    }
    give_up_after(app, attempt, INSTALL_WAIT, Dialog::InstallFailed);
}

fn give_up_after<R: Runtime>(app: &AppHandle<R>, attempt: u64, wait: Duration, dialog: Dialog) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(wait);
        if update_check().time_out(attempt) {
            show_idle(&app);
            present(&app, dialog);
        }
    });
}

fn present<R: Runtime>(app: &AppHandle<R>, dialog: Dialog) {
    let current = app.package_info().version.to_string();
    let message = Message::of(
        &dialog,
        &current,
        UpdateWording::of(Language::of_this_computer()),
    );
    let buttons = match message.decline {
        Some(decline) => {
            MessageDialogButtons::OkCancelCustom(message.confirm.to_string(), decline.to_string())
        }
        None => MessageDialogButtons::OkCustom(message.confirm.to_string()),
    };
    bring_to_front(app);
    let handle = app.clone();
    app.dialog()
        .message(message.detail)
        .title(message.title)
        .kind(MessageDialogKind::Info)
        .buttons(buttons)
        .show(move |confirmed| {
            if confirmed {
                follow_up(&handle, &dialog);
            }
        });
}

fn follow_up<R: Runtime>(app: &AppHandle<R>, dialog: &Dialog) {
    match dialog {
        Dialog::Offer(_) => install(app),
        Dialog::Restart(_) => app.restart(),
        _ => {}
    }
}

fn bring_to_front<R: Runtime>(app: &AppHandle<R>) {
    let shown = app.run_on_main_thread(|| {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        #[allow(deprecated)]
        NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    });
    if let Err(error) = shown {
        eprintln!("the app did not come forward for its update dialog: {error}");
    }
}

fn show_busy<R: Runtime>(app: &AppHandle<R>, title_of: fn(UpdateWording) -> &'static str) {
    let title = title_of(UpdateWording::of(Language::of_this_computer()));
    show_update_item(app, title, false);
}

fn show_idle<R: Runtime>(app: &AppHandle<R>) {
    let title = Wording::of(Language::of_this_computer()).check_for_updates;
    show_update_item(app, title, true);
}

fn show_update_item<R: Runtime>(app: &AppHandle<R>, title: &'static str, is_enabled: bool) {
    let shown =
        app.run_on_main_thread(move || menu_bar_native::show_update_check(title, is_enabled));
    if let Err(error) = shown {
        eprintln!("the menu bar kept an old update check item: {error}");
    }
}

fn check_answer_in(payload: &str) -> Option<CheckAnswer> {
    serde_json::from_str(payload).ok()
}

fn install_answer_in(payload: &str) -> Option<InstallAnswer> {
    serde_json::from_str(payload).ok()
}

fn named_version(version: Option<String>) -> Option<String> {
    version
        .map(|version| version.trim().to_string())
        .filter(|version| !version.is_empty())
}

fn dialog_of_check(answer: Option<CheckAnswer>) -> Dialog {
    let Some(answer) = answer else {
        return Dialog::CouldNotCheck;
    };
    let version = named_version(answer.version);
    match (answer.outcome, version) {
        (CheckOutcome::Current, _) => Dialog::UpToDate,
        (CheckOutcome::Installing, _) => Dialog::AlreadyDownloading,
        (CheckOutcome::Available, Some(version)) => Dialog::Offer(version),
        (CheckOutcome::Ready, Some(version)) => Dialog::Restart(version),
        (CheckOutcome::Unreachable | CheckOutcome::Available | CheckOutcome::Ready, _) => {
            Dialog::CouldNotCheck
        }
    }
}

fn dialog_of_install(answer: Option<InstallAnswer>) -> Dialog {
    let Some(answer) = answer else {
        return Dialog::InstallFailed;
    };
    match (answer.outcome, named_version(answer.version)) {
        (InstallOutcome::Installed, Some(version)) => Dialog::Restart(version),
        _ => Dialog::InstallFailed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(payload: &str) -> Dialog {
        dialog_of_check(check_answer_in(payload))
    }

    fn installed(payload: &str) -> Dialog {
        dialog_of_install(install_answer_in(payload))
    }

    #[test]
    fn a_second_click_while_checking_or_installing_starts_nothing() {
        let mut check = UpdateCheck::idle();
        assert_eq!(check.begin(Stage::Checking), Some(1));
        assert_eq!(check.begin(Stage::Checking), None);
        assert_eq!(check.begin(Stage::Installing), None);
        assert!(check.settle(|stage| matches!(stage, Stage::Checking(_))));
        assert_eq!(check.begin(Stage::Installing), Some(2));
        assert_eq!(check.begin(Stage::Checking), None);
    }

    #[test]
    fn an_answer_counts_only_for_the_step_that_waits_for_it() {
        let mut check = UpdateCheck::idle();
        assert!(!check.settle(|stage| matches!(stage, Stage::Checking(_))));
        check.begin(Stage::Installing);
        assert!(!check.settle(|stage| matches!(stage, Stage::Checking(_))));
        assert!(check.settle(|stage| matches!(stage, Stage::Installing(_))));
        assert!(!check.settle(|stage| matches!(stage, Stage::Installing(_))));
    }

    #[test]
    fn a_wait_from_an_earlier_click_does_not_end_a_later_one() {
        let mut check = UpdateCheck::idle();
        let earlier = check.begin(Stage::Checking).unwrap();
        check.settle(|stage| matches!(stage, Stage::Checking(_)));
        let later = check.begin(Stage::Installing).unwrap();
        assert!(!check.time_out(earlier));
        assert!(check.time_out(later));
        assert!(!check.time_out(later));
    }

    #[test]
    fn each_check_the_page_answers_leads_to_its_dialog() {
        assert_eq!(
            checked(r#"{"outcome":"current","version":null}"#),
            Dialog::UpToDate
        );
        assert_eq!(
            checked(r#"{"outcome":"available","version":" 0.0.24 "}"#),
            Dialog::Offer("0.0.24".into())
        );
        assert_eq!(
            checked(r#"{"outcome":"ready","version":"0.0.24"}"#),
            Dialog::Restart("0.0.24".into())
        );
        assert_eq!(
            checked(r#"{"outcome":"installing","version":null}"#),
            Dialog::AlreadyDownloading
        );
        assert_eq!(
            checked(r#"{"outcome":"unreachable","version":null}"#),
            Dialog::CouldNotCheck
        );
    }

    #[test]
    fn an_update_without_a_version_or_an_unreadable_answer_could_not_be_checked() {
        assert_eq!(
            checked(r#"{"outcome":"available","version":"  "}"#),
            Dialog::CouldNotCheck
        );
        assert_eq!(checked(r#"{"outcome":"ready"}"#), Dialog::CouldNotCheck);
        assert_eq!(
            checked(r#"{"outcome":"later","version":null}"#),
            Dialog::CouldNotCheck
        );
        assert_eq!(checked("null"), Dialog::CouldNotCheck);
    }

    #[test]
    fn only_an_installed_version_asks_to_restart() {
        assert_eq!(
            installed(r#"{"outcome":"installed","version":"0.0.24"}"#),
            Dialog::Restart("0.0.24".into())
        );
        assert_eq!(
            installed(r#"{"outcome":"installed","version":null}"#),
            Dialog::InstallFailed
        );
        assert_eq!(
            installed(r#"{"outcome":"failed","version":"0.0.24"}"#),
            Dialog::InstallFailed
        );
        assert_eq!(installed("{}"), Dialog::InstallFailed);
    }

    #[test]
    fn an_offer_names_both_versions_and_asks_before_installing() {
        let korean = Message::of(
            &Dialog::Offer("0.0.24".into()),
            "0.0.23",
            UpdateWording::of(Language::Ko),
        );
        assert_eq!(
            korean,
            Message {
                title: "새 버전이 나왔어요".into(),
                detail: "0.0.24 버전을 설치할 수 있어요. 지금은 0.0.23 버전을 쓰고 있어요.".into(),
                confirm: "업데이트",
                decline: Some("나중에"),
            }
        );
        let english = Message::of(
            &Dialog::Restart("0.0.24".into()),
            "0.0.23",
            UpdateWording::of(Language::En),
        );
        assert_eq!(
            (english.detail.as_str(), english.confirm, english.decline),
            (
                "Restart Intern Kim to use 0.0.24.",
                "Restart",
                Some("Later")
            )
        );
    }

    #[test]
    fn a_dialog_with_nothing_to_choose_only_acknowledges() {
        let up_to_date = Message::of(&Dialog::UpToDate, "0.0.23", UpdateWording::of(Language::Ko));
        assert_eq!(
            (
                up_to_date.detail.as_str(),
                up_to_date.confirm,
                up_to_date.decline
            ),
            ("지금 쓰는 0.0.23 버전이 가장 최신이에요.", "확인", None)
        );
        for dialog in [
            Dialog::CouldNotCheck,
            Dialog::AlreadyDownloading,
            Dialog::InstallFailed,
        ] {
            assert_eq!(
                Message::of(&dialog, "0.0.23", UpdateWording::of(Language::En)).decline,
                None
            );
        }
    }
}
