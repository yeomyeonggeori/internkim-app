use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::{ipc::Channel, AppHandle, Manager, RunEvent, Runtime, State, Url};

const ATTENDANCE_PAGE_URL: &str = "ai.intern.kim.widget:/attendance/";

#[derive(Default)]
pub struct OpenedPage(Mutex<Delivery>);

#[derive(Default)]
struct Delivery {
    follower: Option<Channel<()>>,
    untaken: Option<String>,
}

impl OpenedPage {
    fn open(&self, path: &str) -> tauri::Result<()> {
        let mut delivery = self.delivery();
        delivery.untaken = Some(path.to_string());
        delivery.tell_follower()
    }

    fn follow(&self, follower: Channel<()>) -> tauri::Result<()> {
        let mut delivery = self.delivery();
        delivery.follower = Some(follower);
        delivery.tell_follower()
    }

    fn take(&self) -> Option<String> {
        self.delivery().untaken.take()
    }

    fn delivery(&self) -> MutexGuard<'_, Delivery> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Delivery {
    fn tell_follower(&self) -> tauri::Result<()> {
        match (&self.follower, &self.untaken) {
            (Some(follower), Some(_)) => follower.send(()),
            _ => Ok(()),
        }
    }
}

#[tauri::command]
pub fn follow_opened_page(
    opened_page: State<'_, OpenedPage>,
    on_opened: Channel<()>,
) -> tauri::Result<()> {
    opened_page.follow(on_opened)
}

#[tauri::command]
pub fn take_opened_page(opened_page: State<'_, OpenedPage>) -> Option<String> {
    opened_page.take()
}

pub fn open_on_widget_tap<R: Runtime>(app: &AppHandle<R>, event: &RunEvent) {
    let RunEvent::Opened { urls } = event else {
        return;
    };
    if let Some(path) = urls.iter().find_map(page_path) {
        if let Err(failure) = app.state::<OpenedPage>().open(path) {
            eprintln!("the page was not told about a widget tap: {failure}");
        }
    }
}

fn page_path(url: &Url) -> Option<&str> {
    (url.as_str() == ATTENDANCE_PAGE_URL).then(|| url.path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    fn counting_channel() -> (Channel<()>, Arc<AtomicUsize>) {
        let told = Arc::new(AtomicUsize::new(0));
        let count = told.clone();
        let channel = Channel::new(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });
        (channel, told)
    }

    #[test]
    fn a_tap_before_the_page_follows_is_told_once_it_does() {
        let opened_page = OpenedPage::default();
        opened_page.open("/attendance/").unwrap();
        let (page, told) = counting_channel();
        opened_page.follow(page).unwrap();
        assert_eq!(told.load(Ordering::SeqCst), 1);
        assert_eq!(opened_page.take().as_deref(), Some("/attendance/"));
        assert_eq!(opened_page.take(), None);
    }

    #[test]
    fn a_tap_told_to_a_page_that_is_gone_waits_for_the_next_page() {
        let opened_page = OpenedPage::default();
        let (gone, _) = counting_channel();
        opened_page.follow(gone).unwrap();
        opened_page.open("/attendance/").unwrap();
        let (loaded, told) = counting_channel();
        opened_page.follow(loaded).unwrap();
        assert_eq!(told.load(Ordering::SeqCst), 1);
        assert_eq!(opened_page.take().as_deref(), Some("/attendance/"));
    }

    #[test]
    fn a_page_that_took_its_tap_hears_of_the_next_one_only() {
        let opened_page = OpenedPage::default();
        let (page, told) = counting_channel();
        opened_page.follow(page).unwrap();
        assert_eq!(told.load(Ordering::SeqCst), 0);
        opened_page.open("/attendance/").unwrap();
        opened_page.take();
        opened_page.open("/attendance/").unwrap();
        assert_eq!(told.load(Ordering::SeqCst), 2);
        assert_eq!(opened_page.take().as_deref(), Some("/attendance/"));
    }

    #[test]
    fn only_the_widget_address_opens_a_page() {
        let widget = Url::parse(ATTENDANCE_PAGE_URL).unwrap();
        let other = Url::parse("https://example.com/attendance").unwrap();
        assert_eq!(page_path(&widget), Some("/attendance/"));
        assert_eq!(page_path(&other), None);
    }

    #[test]
    fn both_widgets_open_the_address_this_plugin_reads() {
        let quoted = format!("\"{ATTENDANCE_PAGE_URL}\"");
        let android = include_str!(
            "../../android/src/main/java/ai/intern/kim/attendance/AttendanceAppLaunch.java"
        );
        let ios =
            include_str!("../../../src-tauri/gen/apple/AttendanceWidget/AttendancePageLink.swift");
        assert!(android.contains(&quoted));
        assert!(ios.contains(&quoted));
    }
}
