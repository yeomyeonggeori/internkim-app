use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const ASK_EVENT: &str = "menu-bar://ask";
pub const ASK_STATE_EVENT: &str = "menu-bar://ask-state";
pub const OPEN_ANSWER_EVENT: &str = "menu-bar://open-answer";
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

impl Ask {
    pub fn question(&self) -> Option<String> {
        match self {
            Ask::Text { text } => Some(text.clone()),
            Ask::Recording { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerPlace {
    #[serde(rename = "messageID")]
    pub message_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    NotHeard,
    NotSent,
    NoAnswer,
    PageSilent,
    NoMicrophone,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "phase")]
pub enum AskReport {
    Working {
        #[serde(default)]
        question: Option<String>,
    },
    Answered {
        answer: AnswerPlace,
    },
    Failed {
        failure: Failure,
    },
}

pub fn ask_report_in(payload: &str) -> Option<AskReport> {
    serde_json::from_str(payload).ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Quiet,
    Waiting { question: Option<String> },
    Failed(Failure),
}

#[derive(Clone, Copy)]
pub struct ComposerWording {
    pub placeholder: &'static str,
    pub transcribing: &'static str,
    pub retry: &'static str,
    pub not_heard: &'static str,
    pub not_sent: &'static str,
    pub no_answer: &'static str,
    pub page_silent: &'static str,
    pub no_microphone: &'static str,
}

impl ComposerWording {
    pub fn line_of(&self, status: &Status) -> Option<String> {
        match status {
            Status::Quiet => None,
            Status::Waiting { question: Some(question) } => Some(question.clone()),
            Status::Waiting { question: None } => Some(self.transcribing.to_string()),
            Status::Failed(failure) => Some(self.failure(*failure).to_string()),
        }
    }

    fn failure(&self, failure: Failure) -> &'static str {
        match failure {
            Failure::NotHeard => self.not_heard,
            Failure::NotSent => self.not_sent,
            Failure::NoAnswer => self.no_answer,
            Failure::PageSilent => self.page_silent,
            Failure::NoMicrophone => self.no_microphone,
        }
    }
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
    Preparing(f64),
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Idle,
    Recording,
}

pub fn hand_off_lapsed(handed_at: Option<Instant>, now: Instant) -> bool {
    handed_at.is_some_and(|handed_at| now.duration_since(handed_at) >= HAND_OFF)
}

pub fn button_for(activity: Activity, has_text: bool, speech: Speech) -> Button {
    match activity {
        Activity::Recording => Button::Stop,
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
    fn reads_what_the_page_reports_about_an_ask() {
        assert_eq!(
            ask_report_in(r#"{"phase":"working"}"#),
            Some(AskReport::Working { question: None })
        );
        assert_eq!(
            ask_report_in(r#"{"phase":"working","question":"내일 일정 알려줘"}"#),
            Some(AskReport::Working {
                question: Some("내일 일정 알려줘".into())
            })
        );
        assert_eq!(
            ask_report_in(r#"{"phase":"answered","answer":{"messageID":"m1"}}"#),
            Some(AskReport::Answered {
                answer: AnswerPlace {
                    message_id: "m1".into()
                }
            })
        );
        assert_eq!(
            ask_report_in(r#"{"phase":"failed","failure":"no_answer"}"#),
            Some(AskReport::Failed {
                failure: Failure::NoAnswer
            })
        );
        assert_eq!(ask_report_in(r#"{"phase":"answered"}"#), None);
        assert_eq!(ask_report_in(r#"{"phase":"thinking"}"#), None);
    }

    #[test]
    fn the_line_above_the_composer_says_what_is_happening() {
        let wording = ComposerWording {
            placeholder: "물어보기",
            transcribing: "받아쓰는 중",
            retry: "다시",
            not_heard: "못 알아들었어요",
            not_sent: "보내지 못했어요",
            no_answer: "답이 오지 않았어요",
            page_silent: "앱이 응답하지 않아요",
            no_microphone: "마이크를 쓸 수 없어요",
        };
        assert_eq!(wording.line_of(&Status::Quiet), None);
        assert_eq!(
            wording.line_of(&Status::Waiting { question: None }).as_deref(),
            Some("받아쓰는 중")
        );
        assert_eq!(
            wording
                .line_of(&Status::Waiting {
                    question: Some("내일 일정".into())
                })
                .as_deref(),
            Some("내일 일정")
        );
        assert_eq!(
            wording.line_of(&Status::Failed(Failure::PageSilent)).as_deref(),
            Some("앱이 응답하지 않아요")
        );
    }
}
