use crate::macos_window_lifecycle::show_main_window;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use tauri::{
    menu::{Menu, MenuEvent, MenuItem, MenuItemKind},
    AppHandle, Emitter, Listener, Manager, Runtime,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

pub const CHECK_REQUESTED_EVENT: &str = "app-update://check-requested";
pub const CHECK_HEARD_EVENT: &str = "app-update://check-heard";
const CHECK_FOR_UPDATES_ITEM_ID: &str = "check-for-updates";
const CHECK_FOR_UPDATES_LABEL: &str = "Check for Updates…";
const POSITION_AFTER_ABOUT: usize = 1;
const MAIN_WINDOW_LABEL: &str = "main";
const ANSWER_WAIT: Duration = Duration::from_secs(3);

pub fn default_menu_with_update_check<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::default(app)?;
    let Some(MenuItemKind::Submenu(application_menu)) = menu.items()?.into_iter().next() else {
        return Ok(menu);
    };
    let check = MenuItem::with_id(
        app,
        CHECK_FOR_UPDATES_ITEM_ID,
        CHECK_FOR_UPDATES_LABEL,
        true,
        None::<&str>,
    )?;
    application_menu.insert(&check, POSITION_AFTER_ABOUT)?;
    Ok(menu)
}

pub fn check_for_updates_on_click<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    answer_click(app, &event, ANSWER_WAIT, tell_the_page_did_not_answer);
}

fn answer_click<R: Runtime>(
    app: &AppHandle<R>,
    event: &MenuEvent,
    wait: Duration,
    when_unanswered: impl FnOnce(&AppHandle<R>) + Send + 'static,
) -> Option<JoinHandle<()>> {
    if event.id() != CHECK_FOR_UPDATES_ITEM_ID {
        return None;
    }
    show_main_window(app);
    Some(ask_the_page_to_check(app, wait, when_unanswered))
}

fn ask_the_page_to_check<R: Runtime>(
    app: &AppHandle<R>,
    wait: Duration,
    when_unanswered: impl FnOnce(&AppHandle<R>) + Send + 'static,
) -> JoinHandle<()> {
    let heard = Arc::new(AtomicBool::new(false));
    let heard_by_listener = Arc::clone(&heard);
    let listener = app.once_any(CHECK_HEARD_EVENT, move |_| {
        heard_by_listener.store(true, Ordering::SeqCst)
    });
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, CHECK_REQUESTED_EVENT, ()) {
        eprintln!("the page was not asked to check for updates: {error}");
    }
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(wait);
        app.unlisten(listener);
        if !heard.load(Ordering::SeqCst) {
            when_unanswered(&app);
        }
    })
}

fn tell_the_page_did_not_answer<R: Runtime>(app: &AppHandle<R>) {
    let language = Language::of_locale(tauri_plugin_os::locale().as_deref());
    let wording = Wording::of(language);
    let dialog = app
        .dialog()
        .message(wording.message)
        .title(wording.title)
        .kind(MessageDialogKind::Warning);
    let dialog = match app.get_webview_window(MAIN_WINDOW_LABEL) {
        Some(window) => dialog.parent(&window),
        None => dialog,
    };
    dialog.show(|_| {});
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Language {
    En,
    Ko,
}

impl Language {
    fn of_locale(locale: Option<&str>) -> Self {
        let primary = locale.and_then(|tag| tag.split(['-', '_']).next());
        match primary {
            Some("ko") => Self::Ko,
            _ => Self::En,
        }
    }
}

struct Wording {
    title: &'static str,
    message: &'static str,
}

impl Wording {
    fn of(language: Language) -> Self {
        match language {
            Language::Ko => Self {
                title: "업데이트를 확인하지 못했습니다",
                message: "internkim 화면이 응답하지 않았습니다. 인터넷 연결을 확인하고, 화면이 열린 뒤 다시 시도해 주세요.",
            },
            Language::En => Self {
                title: "Could not check for updates",
                message: "The internkim page did not respond. Check the internet connection, and try again once the page has loaded.",
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use tauri::{menu::MenuId, test::mock_app, App};

    const SHORT_WAIT: Duration = Duration::from_millis(200);

    fn click_on(item: &str) -> MenuEvent {
        MenuEvent {
            id: MenuId::new(item),
        }
    }

    fn page_that_answers<R: Runtime>(app: &App<R>) {
        let handle = app.handle().clone();
        app.listen_any(CHECK_REQUESTED_EVENT, move |_| {
            handle.emit(CHECK_HEARD_EVENT, ()).unwrap();
        });
    }

    fn requests_heard_by_the_page<R: Runtime>(app: &App<R>) -> mpsc::Receiver<()> {
        let (heard, requests) = mpsc::channel();
        app.listen_any(CHECK_REQUESTED_EVENT, move |_| heard.send(()).unwrap());
        requests
    }

    fn click_and_report_notice<R: Runtime>(app: &App<R>, item: &str) -> Option<bool> {
        let (noticed, notices) = mpsc::channel();
        let asking = answer_click(app.handle(), &click_on(item), SHORT_WAIT, move |_| {
            noticed.send(()).unwrap()
        })?;
        asking.join().unwrap();
        Some(notices.try_recv().is_ok())
    }

    #[test]
    fn another_menu_item_asks_the_page_nothing() {
        let app = mock_app();
        let requests = requests_heard_by_the_page(&app);
        assert_eq!(click_and_report_notice(&app, "quit"), None);
        assert!(requests.try_recv().is_err());
    }

    #[test]
    fn checking_for_updates_asks_the_page_and_says_nothing_more_when_it_answers() {
        let app = mock_app();
        let requests = requests_heard_by_the_page(&app);
        page_that_answers(&app);
        assert_eq!(
            click_and_report_notice(&app, CHECK_FOR_UPDATES_ITEM_ID),
            Some(false)
        );
        assert!(requests.try_recv().is_ok());
    }

    #[test]
    fn a_page_that_does_not_answer_leaves_the_app_to_say_so() {
        let app = mock_app();
        let requests = requests_heard_by_the_page(&app);
        assert_eq!(
            click_and_report_notice(&app, CHECK_FOR_UPDATES_ITEM_ID),
            Some(true)
        );
        assert!(requests.try_recv().is_ok());
    }

    #[test]
    fn an_answer_to_an_earlier_click_does_not_count_for_a_later_one() {
        let app = mock_app();
        assert_eq!(
            click_and_report_notice(&app, CHECK_FOR_UPDATES_ITEM_ID),
            Some(true)
        );
        app.handle().emit(CHECK_HEARD_EVENT, ()).unwrap();
        assert_eq!(
            click_and_report_notice(&app, CHECK_FOR_UPDATES_ITEM_ID),
            Some(true)
        );
    }

    #[test]
    fn says_it_in_korean_to_a_korean_mac_and_in_english_otherwise() {
        assert_eq!(Language::of_locale(Some("ko-KR")), Language::Ko);
        assert_eq!(Language::of_locale(Some("ko")), Language::Ko);
        assert_eq!(Language::of_locale(Some("ko_KR")), Language::Ko);
        assert_eq!(Language::of_locale(Some("en-US")), Language::En);
        assert_eq!(Language::of_locale(Some("kok-IN")), Language::En);
        assert_eq!(Language::of_locale(None), Language::En);
    }
}
