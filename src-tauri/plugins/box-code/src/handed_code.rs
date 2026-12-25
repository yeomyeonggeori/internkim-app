use serde::Serialize;
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::{ipc::Channel, State, Url};
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
use tauri::{AppHandle, Manager, RunEvent, Runtime};

const SCHEME: &str = "ai.intern.kim.box";
const PATH: &str = "/code";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HandedCode {
    public_key: String,
    code: String,
}

#[derive(Default)]
pub struct HandedCodes(Mutex<Delivery>);

#[derive(Default)]
struct Delivery {
    follower: Option<Channel<()>>,
    untaken: Option<HandedCode>,
}

impl HandedCodes {
    #[cfg_attr(not(any(target_os = "macos", target_os = "ios", target_os = "android")), allow(dead_code))]
    fn hand(&self, handed: HandedCode) -> tauri::Result<()> {
        let mut delivery = self.delivery();
        delivery.untaken = Some(handed);
        delivery.tell_follower()
    }

    fn follow(&self, follower: Channel<()>) -> tauri::Result<()> {
        let mut delivery = self.delivery();
        delivery.follower = Some(follower);
        delivery.tell_follower()
    }

    fn take(&self) -> Option<HandedCode> {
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
pub fn follow_handed_code(handed: State<'_, HandedCodes>, on_handed: Channel<()>) -> tauri::Result<()> {
    handed.follow(on_handed)
}

#[tauri::command]
pub fn take_handed_code(handed: State<'_, HandedCodes>) -> Option<HandedCode> {
    handed.take()
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
pub fn keep_code_handed_by_a_box_page<R: Runtime>(app: &AppHandle<R>, event: &RunEvent) {
    let RunEvent::Opened { urls } = event else {
        return;
    };
    if let Some(handed) = urls.iter().find_map(handed_code) {
        if let Err(failure) = app.state::<HandedCodes>().hand(handed) {
            eprintln!("the page was not told about a handed code: {failure}");
        }
    }
}

#[cfg_attr(not(any(target_os = "macos", target_os = "ios", target_os = "android")), allow(dead_code))]
fn handed_code(url: &Url) -> Option<HandedCode> {
    if url.scheme() != SCHEME || url.path() != PATH {
        return None;
    }
    let carried = |name: &str| url.query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned());
    Some(HandedCode { public_key: carried("box")?, code: carried("code")? })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    fn handed() -> HandedCode {
        handed_code(&Url::parse("ai.intern.kim.box:/code?box=KEY&code=ABCD-EFGH").unwrap()).unwrap()
    }

    #[test]
    fn only_the_box_page_address_carries_a_code() {
        assert_eq!(handed(), HandedCode { public_key: "KEY".into(), code: "ABCD-EFGH".into() });
        for other in [
            "ai.intern.kim.widget:/attendance/",
            "https://example.com/code?box=KEY&code=ABCD-EFGH",
            "ai.intern.kim.box:/code?box=KEY",
        ] {
            assert_eq!(handed_code(&Url::parse(other).unwrap()), None, "{other}");
        }
    }

    #[test]
    fn a_code_handed_before_the_page_follows_waits_and_is_taken_once() {
        let codes = HandedCodes::default();
        codes.hand(handed()).unwrap();
        let told = Arc::new(AtomicUsize::new(0));
        let count = told.clone();
        codes
            .follow(Channel::new(move |_| {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }))
            .unwrap();
        assert_eq!(told.load(Ordering::SeqCst), 1);
        assert_eq!(codes.take(), Some(handed()));
        assert_eq!(codes.take(), None);
    }

    #[test]
    fn every_platform_opens_the_app_on_the_address_this_plugin_reads() {
        let android = include_str!("../../../gen/android/app/src/main/AndroidManifest.xml");
        let ios = include_str!("../../../gen/apple/internkim-tauri_iOS/Info.plist");
        let ios_project = include_str!("../../../gen/apple/project.yml");
        let mac = include_str!("../../../macos/Info.plist");
        assert!(android.contains(&format!("android:scheme=\"{SCHEME}\"")));
        assert!(ios.contains(&format!("<string>{SCHEME}</string>")));
        assert!(ios_project.contains(&format!("CFBundleURLSchemes: [{SCHEME}]")));
        assert!(mac.contains(&format!("<string>{SCHEME}</string>")));
    }
}
