use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const ASK_EVENT: &str = "menu-bar://ask";
pub const ASK_STATE_EVENT: &str = "menu-bar://ask-state";
pub const HAND_OFF: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub content_base64: String,
    pub content_type: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Ask {
    Text { text: String },
    Recording { recording: Recording },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskPhase {
    Working,
    Answered,
    Failed,
}

#[derive(Debug, Deserialize)]
struct AskState {
    phase: AskPhase,
}

pub fn ask_phase_in(payload: &str) -> Option<AskPhase> {
    serde_json::from_str::<AskState>(payload)
        .ok()
        .map(|state| state.phase)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Speech {
    Unavailable,
    Preparing(f64),
    Ready,
}

impl Speech {
    pub fn of(readiness: Option<f64>) -> Self {
        match readiness {
            None => Self::Unavailable,
            Some(fraction) if fraction >= 1.0 => Self::Ready,
            Some(fraction) => Self::Preparing(fraction.clamp(0.0, 1.0)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Button {
    Microphone,
    Send,
    Stop,
    Waiting,
    Preparing(f64),
    Failed,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Idle,
    Recording,
    Working,
    Failed,
}

pub fn hand_off_lapsed(handed_at: Option<Instant>, now: Instant) -> bool {
    handed_at.is_some_and(|handed_at| now.duration_since(handed_at) >= HAND_OFF)
}

pub fn button_for(activity: Activity, has_text: bool, speech: Speech) -> Button {
    match activity {
        Activity::Recording => Button::Stop,
        Activity::Working => Button::Waiting,
        Activity::Failed => Button::Failed,
        Activity::Idle if has_text => Button::Send,
        Activity::Idle => match speech {
            Speech::Ready => Button::Microphone,
            Speech::Preparing(fraction) => Button::Preparing(fraction),
            Speech::Unavailable => Button::Disabled,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_offers_the_microphone_only_once_speech_is_ready() {
        assert_eq!(
            button_for(Activity::Idle, false, Speech::Ready),
            Button::Microphone
        );
        assert_eq!(
            button_for(Activity::Idle, false, Speech::of(Some(0.42))),
            Button::Preparing(0.42)
        );
        assert_eq!(
            button_for(Activity::Idle, false, Speech::of(None)),
            Button::Disabled
        );
        assert_eq!(
            button_for(Activity::Idle, true, Speech::of(None)),
            Button::Send
        );
        assert_eq!(
            button_for(Activity::Recording, false, Speech::Ready),
            Button::Stop
        );
        assert_eq!(
            button_for(Activity::Working, true, Speech::Ready),
            Button::Waiting
        );
    }

    #[test]
    fn an_ask_the_page_never_took_lapses_after_the_hand_off() {
        let handed_at = Instant::now();
        assert!(!hand_off_lapsed(Some(handed_at), handed_at + HAND_OFF / 2));
        assert!(hand_off_lapsed(Some(handed_at), handed_at + HAND_OFF));
        assert!(!hand_off_lapsed(None, handed_at + HAND_OFF * 2));
    }

    #[test]
    fn readiness_past_one_counts_as_ready() {
        assert_eq!(Speech::of(Some(1.0)), Speech::Ready);
        assert_eq!(Speech::of(Some(-0.5)), Speech::Preparing(0.0));
    }

    #[test]
    fn an_ask_carries_the_names_the_page_reads() {
        let text = Ask::Text {
            text: "내일 일정 알려줘".into(),
        };
        assert_eq!(
            serde_json::to_string(&text).unwrap(),
            r#"{"kind":"text","text":"내일 일정 알려줘"}"#
        );
        let recording = Ask::Recording {
            recording: Recording {
                content_base64: "UklGRg==".into(),
                content_type: "audio/wav",
            },
        };
        assert_eq!(
            serde_json::to_string(&recording).unwrap(),
            r#"{"kind":"recording","recording":{"contentBase64":"UklGRg==","contentType":"audio/wav"}}"#
        );
    }

    #[test]
    fn reads_the_phase_the_page_reports() {
        assert_eq!(
            ask_phase_in(r#"{"phase":"answered"}"#),
            Some(AskPhase::Answered)
        );
        assert_eq!(ask_phase_in(r#"{"phase":"thinking"}"#), None);
    }
}
