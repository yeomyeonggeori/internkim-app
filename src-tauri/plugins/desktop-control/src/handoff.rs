use crate::station::ERROR_FIELD;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Runtime};

pub const HELD_EVENT: &str = "desktop-control://handoff-held";
pub const RELEASED_EVENT: &str = "desktop-control://handoff-released";
const KIND_FIELD: &str = "kind";
const HANDOFF_ID_FIELD: &str = "handoffID";
const HAND_OVER: &str = "hand_over";
const LET_GO: &str = "let_go";
const TAKE_BACK: &str = "take_back";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeldHandoff {
    pub handoff_id: String,
    pub process_id: Option<i32>,
}

#[derive(Debug, PartialEq)]
enum Signal {
    Held(HeldHandoff),
    Released,
}

pub fn tell<R: Runtime>(app: &AppHandle<R>, work: &Value, answer: &Value) {
    let told = match signal_of(work, answer) {
        Some(Signal::Held(held)) => app.emit(HELD_EVENT, held),
        Some(Signal::Released) => app.emit(RELEASED_EVENT, ()),
        None => return,
    };
    if let Err(error) = told {
        eprintln!("the handoff bar was not told about a handoff: {error}");
    }
}

fn signal_of(work: &Value, answer: &Value) -> Option<Signal> {
    match work[KIND_FIELD].as_str()? {
        HAND_OVER => held_in(work, answer).map(Signal::Held),
        LET_GO | TAKE_BACK => Some(Signal::Released),
        _ => None,
    }
}

fn held_in(work: &Value, answer: &Value) -> Option<HeldHandoff> {
    let failed = answer[ERROR_FIELD]
        .as_str()
        .is_some_and(|error| !error.is_empty());
    let page = &answer["page"];
    if failed || page["windowed"] != Value::Bool(true) {
        return None;
    }
    let handoff_id = work[HANDOFF_ID_FIELD]
        .as_str()
        .filter(|id| !id.is_empty())?;
    Some(HeldHandoff {
        handoff_id: handoff_id.to_string(),
        process_id: page["processID"]
            .as_i64()
            .and_then(|id| i32::try_from(id).ok()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn handed_over(handoff_id: &str) -> Value {
        json!({ "requestID": "request-1", "requester": "sample@example.com", "kind": "hand_over", "handoffID": handoff_id })
    }

    #[test]
    fn a_window_handed_over_is_held_in_the_chrome_that_shows_it() {
        let answer = json!({ "page": { "url": "https://portal.example.com/login", "windowed": true, "processID": 4242 } });

        assert_eq!(
            signal_of(&handed_over("handoff-1"), &answer),
            Some(Signal::Held(HeldHandoff {
                handoff_id: "handoff-1".to_string(),
                process_id: Some(4242),
            }))
        );
    }

    #[test]
    fn nothing_is_held_for_a_screen_shown_elsewhere_a_failure_or_a_handoff_never_named() {
        let moli = json!({ "page": { "url": "https://portal.example.com/login" } });
        let failed = json!({ "error": "the browser window could not be brought forward", "page": { "windowed": true } });
        let windowed = json!({ "page": { "windowed": true } });

        assert_eq!(signal_of(&handed_over("handoff-1"), &moli), None);
        assert_eq!(signal_of(&handed_over("handoff-1"), &failed), None);
        assert_eq!(signal_of(&handed_over(""), &windowed), None);
    }

    #[test]
    fn letting_go_or_taking_back_releases_it_and_other_work_says_nothing() {
        let let_go = json!({ "requester": "sample@example.com", "kind": "let_go" });
        let take_back = json!({ "requester": "sample@example.com", "kind": "take_back" });
        let read = json!({ "requester": "sample@example.com", "kind": "read" });
        let shell = json!({ "command": "printf hi" });

        assert_eq!(signal_of(&let_go, &json!({})), Some(Signal::Released));
        assert_eq!(signal_of(&take_back, &json!({})), Some(Signal::Released));
        assert_eq!(signal_of(&read, &json!({})), None);
        assert_eq!(signal_of(&shell, &json!({})), None);
    }
}
