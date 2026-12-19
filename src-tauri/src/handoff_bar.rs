use crate::{handoff_bar_native, language::Language};
use serde::Serialize;
use tauri::{App, AppHandle, Emitter, Listener, Runtime};
use tauri_plugin_desktop_control::{HeldHandoff, HELD_EVENT, RELEASED_EVENT};

pub const FINISH_EVENT: &str = "handoff-bar://finish";
pub const HEIGHT: f64 = 36.0;
const TOP_INSET: f64 = 2.0;
const NORMAL_WINDOW_LAYER: i64 = 0;
const MAIN_WINDOW_LABEL: &str = "main";

#[derive(Clone, Copy)]
pub struct Wording {
    pub title: &'static str,
    pub stop: &'static str,
    pub done: &'static str,
}

impl Wording {
    fn of(language: Language) -> Self {
        match language {
            Language::Ko => Self {
                title: "김인턴이 넘겨준 창이에요",
                stop: "그만두기",
                done: "완료",
            },
            Language::En => Self {
                title: "Intern Kim handed you this window",
                stop: "Stop",
                done: "Done",
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Done,
    Abandoned,
}

#[derive(Clone, Serialize)]
struct Finishing<'a> {
    handoff_id: &'a str,
    outcome: Outcome,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowBounds {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListedWindow {
    pub process_id: i32,
    pub layer: i64,
    pub bounds: WindowBounds,
}

pub fn install<R: Runtime>(app: &App<R>) {
    let wording = Wording::of(Language::of_this_computer());
    let showing = app.handle().clone();
    app.listen_any(HELD_EVENT, move |event| {
        let Ok(held) = serde_json::from_str::<HeldHandoff>(event.payload()) else {
            return eprintln!(
                "the handoff bar was told of a handoff it cannot read: {}",
                event.payload()
            );
        };
        let finishing = showing.clone();
        let shown = showing.run_on_main_thread(move || {
            let HeldHandoff {
                handoff_id,
                process_id,
            } = held;
            handoff_bar_native::show(wording, process_id, move |outcome| {
                finish(&finishing, &handoff_id, outcome)
            });
        });
        if let Err(error) = shown {
            eprintln!("the handoff bar did not appear: {error}");
        }
    });
    let hiding = app.handle().clone();
    app.listen_any(RELEASED_EVENT, move |_| {
        if let Err(error) = hiding.run_on_main_thread(handoff_bar_native::hide) {
            eprintln!("the handoff bar stayed after its handoff ended: {error}");
        }
    });
}

fn finish<R: Runtime>(app: &AppHandle<R>, handoff_id: &str, outcome: Outcome) {
    let finishing = Finishing {
        handoff_id,
        outcome,
    };
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, FINISH_EVENT, finishing) {
        eprintln!("the handoff bar's {outcome:?} did not reach the page: {error}");
    }
}

pub fn front_window_of(windows: &[ListedWindow], process_id: i32) -> Option<WindowBounds> {
    windows
        .iter()
        .find(|window| {
            window.process_id == process_id
                && window.layer == NORMAL_WINDOW_LAYER
                && window.bounds.width > 0.0
                && window.bounds.height > 0.0
        })
        .map(|window| window.bounds)
}

pub fn origin_over(window: WindowBounds, width: f64, primary_screen_height: f64) -> (f64, f64) {
    let left = window.left + (window.width - width) / 2.0;
    let bottom = primary_screen_height - window.top - TOP_INSET - HEIGHT;
    (left, bottom)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(process_id: i32, layer: i64, left: f64) -> ListedWindow {
        ListedWindow {
            process_id,
            layer,
            bounds: WindowBounds {
                left,
                top: 60.0,
                width: 1200.0,
                height: 800.0,
            },
        }
    }

    #[test]
    fn the_bar_follows_the_frontmost_ordinary_window_of_the_handed_chrome() {
        let windows = [
            listed(7, NORMAL_WINDOW_LAYER, 10.0),
            listed(4242, 3, 20.0),
            listed(4242, NORMAL_WINDOW_LAYER, 40.0),
            listed(4242, NORMAL_WINDOW_LAYER, 80.0),
        ];

        assert_eq!(
            front_window_of(&windows, 4242).map(|bounds| bounds.left),
            Some(40.0)
        );
        assert_eq!(front_window_of(&windows, 99), None);
    }

    #[test]
    fn the_bar_sits_centred_over_the_top_of_that_window() {
        let window = listed(4242, NORMAL_WINDOW_LAYER, 40.0).bounds;

        assert_eq!(origin_over(window, 300.0, 1000.0), (490.0, 902.0));
    }

    #[test]
    fn a_press_reaches_the_page_as_the_outcome_the_handoff_page_sends() {
        let done = serde_json::to_value(Finishing {
            handoff_id: "handoff-1",
            outcome: Outcome::Done,
        })
        .unwrap();
        let stopped = serde_json::to_value(Outcome::Abandoned).unwrap();

        assert_eq!(
            done,
            serde_json::json!({ "handoff_id": "handoff-1", "outcome": "done" })
        );
        assert_eq!(stopped, serde_json::json!("abandoned"));
    }
}
