use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tauri::{Runtime, Webview};
use tauri_plugin_notifications::NotificationsExt;

const QUICK_ENDING: Duration = Duration::from_secs(10);
const QUICK_ENDINGS_BEFORE_GIVING_UP: u32 = 3;

struct Endings {
    last: Option<Instant>,
    quick_in_a_row: u32,
}

static ENDINGS: Mutex<Endings> = Mutex::new(Endings {
    last: None,
    quick_in_a_row: 0,
});

pub fn reload_after_its_process_ended<R: Runtime>(webview: &Webview<R>) {
    if !is_worth_loading_again(Instant::now()) {
        eprintln!(
            "the page keeps ending its process right after loading, so it is not loaded again"
        );
        return;
    }
    if let Err(error) = webview.notifications().set_click_listener_active(false) {
        eprintln!("a notification tapped before the page is back may not open it: {error}");
    }
    if let Err(error) = webview.reload() {
        eprintln!("the page could not be loaded again after its process ended: {error}");
    }
}

fn is_worth_loading_again(now: Instant) -> bool {
    let mut endings = ENDINGS.lock().unwrap_or_else(PoisonError::into_inner);
    let ended_quickly = endings
        .last
        .is_some_and(|last| now.duration_since(last) < QUICK_ENDING);
    endings.quick_in_a_row = if ended_quickly {
        endings.quick_in_a_row + 1
    } else {
        0
    };
    endings.last = Some(now);
    endings.quick_in_a_row < QUICK_ENDINGS_BEFORE_GIVING_UP
}
