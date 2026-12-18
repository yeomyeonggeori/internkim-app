use crate::{macos_window_lifecycle::show_main_window, menu_bar_section_views};
use serde::{Deserialize, Serialize};
use tauri::{App, AppHandle, Emitter, Listener, Runtime};

pub const SECTIONS_EVENT: &str = "menu-bar://sections";
pub const OPEN_EVENT: &str = "menu-bar://open";
pub const STOP_EVENT: &str = "menu-bar://stop";
const MAIN_WINDOW_LABEL: &str = "main";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Quiet,
    Accent,
    Urgent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BadgeVariant {
    Default,
    Secondary,
    Destructive,
    Outline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Icon {
    Check,
    X,
    Pause,
    Loader,
    Send,
    Calendar,
    Alert,
    Spinner,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Marker {
    Dot {
        #[serde(rename = "isFilled")]
        is_filled: bool,
        #[serde(default)]
        icon: Option<Icon>,
    },
    Badge {
        text: String,
        tone: Tone,
        #[serde(default)]
        variant: Option<BadgeVariant>,
        #[serde(default)]
        icon: Option<Icon>,
    },
    Time {
        text: String,
        #[serde(rename = "endText", default)]
        end_text: Option<String>,
        tone: Tone,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Note {
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub marker: Marker,
    pub title: String,
    pub is_strong: bool,
    pub note: Option<Note>,
    pub detail: Option<String>,
    #[serde(default)]
    pub started_at: Option<i64>,
    #[serde(default)]
    pub can_stop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub id: String,
    pub title: String,
    pub see_all: Option<String>,
    pub empty_text: Option<String>,
    pub rows: Vec<Row>,
}

#[derive(Debug, Deserialize)]
struct SectionsPayload {
    sections: Vec<Section>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenRequest {
    pub section: String,
    #[serde(rename = "rowID")]
    pub row_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StopRequest {
    #[serde(rename = "rowID")]
    pub row_id: String,
}

pub fn follow_the_page<R: Runtime>(app: &App<R>) {
    let handle = app.handle().clone();
    app.listen_any(SECTIONS_EVENT, move |event| {
        let Some(sections) = sections_in(event.payload()) else {
            return eprintln!(
                "the page sent menu bar sections the menu bar cannot read: {}",
                event.payload()
            );
        };
        let shown = handle.run_on_main_thread(move || menu_bar_section_views::show(sections));
        if let Err(error) = shown {
            eprintln!("the menu bar kept its old sections: {error}");
        }
    });
}

pub fn open<R: Runtime>(app: &AppHandle<R>, request: OpenRequest) {
    show_main_window(app);
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, OPEN_EVENT, &request) {
        eprintln!(
            "the page was not asked to open the {} section: {error}",
            request.section
        );
    }
}

pub fn stop<R: Runtime>(app: &AppHandle<R>, request: StopRequest) {
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, STOP_EVENT, &request) {
        eprintln!("the page was not asked to stop {}: {error}", request.row_id);
    }
}

fn sections_in(payload: &str) -> Option<Vec<Section>> {
    serde_json::from_str::<SectionsPayload>(payload)
        .ok()
        .map(|payload| payload.sections)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_marker_the_page_can_send() {
        let sections = sections_in(
            r#"{"sections":[{"id":"runs","title":"김인턴에게 맡긴 일","seeAll":"모두 보기","emptyText":null,"rows":[
                {"id":"run-1","marker":{"kind":"dot","isFilled":true},"title":"주간 보고서 정리","isStrong":true,"note":{"text":"완료","tone":"accent"},"detail":"보고서 초안 쓰는 중"},
                {"id":"task-1","marker":{"kind":"badge","text":"진행","tone":"accent"},"title":"고객사 제안서","isStrong":false,"note":{"text":"오늘까지","tone":"urgent"},"detail":null},
                {"id":"event-1","marker":{"kind":"time","text":"15:00","tone":"quiet"},"title":"주간 회의","isStrong":false,"note":null,"detail":"46분 뒤"}
            ]}]}"#,
        )
        .unwrap();
        let section = &sections[0];
        assert_eq!(section.id, "runs");
        assert_eq!(section.see_all.as_deref(), Some("모두 보기"));
        assert_eq!(section.empty_text, None);
        let markers: Vec<&Marker> = section.rows.iter().map(|row| &row.marker).collect();
        assert_eq!(
            markers,
            vec![
                &Marker::Dot {
                    is_filled: true,
                    icon: None
                },
                &Marker::Badge {
                    text: "진행".into(),
                    tone: Tone::Accent,
                    variant: None,
                    icon: None
                },
                &Marker::Time {
                    text: "15:00".into(),
                    end_text: None,
                    tone: Tone::Quiet
                },
            ]
        );
        assert!(section.rows[0].is_strong);
        assert_eq!(
            section.rows[1].note,
            Some(Note {
                text: "오늘까지".into(),
                tone: Tone::Urgent
            })
        );
        assert_eq!(section.rows[2].detail.as_deref(), Some("46분 뒤"));
    }

    #[test]
    fn an_empty_list_removes_every_section() {
        assert_eq!(sections_in(r#"{"sections":[]}"#), Some(Vec::new()));
    }

    #[test]
    fn a_section_without_rows_keeps_its_empty_text() {
        let sections = sections_in(
            r#"{"sections":[{"id":"events","title":"오늘 일정","seeAll":null,"emptyText":"오늘 남은 일정이 없어요","rows":[]}]}"#,
        )
        .unwrap();
        assert_eq!(
            sections[0].empty_text.as_deref(),
            Some("오늘 남은 일정이 없어요")
        );
        assert!(sections[0].rows.is_empty());
    }

    #[test]
    fn a_marker_names_its_icon_and_an_icon_this_app_does_not_know_draws_nothing() {
        let known: Marker = serde_json::from_str(
            r#"{"kind":"badge","text":"진행 중","tone":"accent","variant":"default","icon":"loader"}"#,
        )
        .unwrap();
        assert_eq!(
            known,
            Marker::Badge {
                text: "진행 중".into(),
                tone: Tone::Accent,
                variant: Some(BadgeVariant::Default),
                icon: Some(Icon::Loader)
            }
        );
        let later: Marker =
            serde_json::from_str(r#"{"kind":"dot","isFilled":true,"icon":"sparkles"}"#).unwrap();
        assert_eq!(
            later,
            Marker::Dot {
                is_filled: true,
                icon: Some(Icon::Unknown)
            }
        );
    }

    #[test]
    fn a_running_row_carries_when_it_started() {
        let sections = sections_in(
            r#"{"sections":[{"id":"runs","title":"t","seeAll":null,"emptyText":null,"rows":[{"id":"run-1","marker":{"kind":"dot","isFilled":false,"icon":"spinner"},"title":"조사","isStrong":false,"note":null,"detail":null,"startedAt":1797590000000}]}]}"#,
        )
        .unwrap();
        assert_eq!(sections[0].rows[0].started_at, Some(1_797_590_000_000));
    }

    #[test]
    fn a_page_that_still_sends_panel_rows_reads() {
        let sections = sections_in(
            r#"{"sections":[{"id":"work","title":"t","seeAll":null,"emptyText":null,"rows":[],"allRows":[]}]}"#,
        )
        .unwrap();
        assert!(sections[0].rows.is_empty());
    }

    #[test]
    fn an_unknown_marker_or_tone_is_refused() {
        assert!(sections_in(
            r#"{"sections":[{"id":"work","title":"t","seeAll":null,"emptyText":null,"rows":[{"id":"a","marker":{"kind":"star"},"title":"t","isStrong":false,"note":null,"detail":null}]}]}"#
        )
        .is_none());
        assert!(sections_in(
            r#"{"sections":[{"id":"work","title":"t","seeAll":null,"emptyText":null,"rows":[{"id":"a","marker":{"kind":"badge","text":"x","tone":"loud"},"title":"t","isStrong":false,"note":null,"detail":null}]}]}"#
        )
        .is_none());
        assert!(sections_in("{}").is_none());
    }

    #[test]
    fn an_open_request_carries_the_names_the_page_reads() {
        let row = OpenRequest {
            section: "work".into(),
            row_id: Some("task-1".into()),
        };
        assert_eq!(
            serde_json::to_string(&row).unwrap(),
            r#"{"section":"work","rowID":"task-1"}"#
        );
        let section = OpenRequest {
            section: "events".into(),
            row_id: None,
        };
        assert_eq!(
            serde_json::to_string(&section).unwrap(),
            r#"{"section":"events","rowID":null}"#
        );
    }
    #[test]
    fn a_badge_carries_the_style_the_page_names_and_none_when_it_names_none() {
        let styled: Marker = serde_json::from_str(
            r#"{"kind":"badge","text":"반려","tone":"quiet","variant":"destructive"}"#,
        )
        .unwrap();
        assert_eq!(
            styled,
            Marker::Badge {
                text: "반려".into(),
                tone: Tone::Quiet,
                variant: Some(BadgeVariant::Destructive),
                icon: None
            }
        );
        let plain: Marker =
            serde_json::from_str(r#"{"kind":"badge","text":"예정","tone":"quiet"}"#).unwrap();
        assert_eq!(
            plain,
            Marker::Badge {
                text: "예정".into(),
                tone: Tone::Quiet,
                variant: None,
                icon: None
            }
        );
    }

    #[test]
    fn a_working_run_says_it_can_be_stopped_and_an_older_page_says_nothing() {
        let sections = sections_in(
            r#"{"sections":[{"id":"runs","title":"t","seeAll":null,"emptyText":null,"rows":[
                {"id":"run-1","marker":{"kind":"dot","isFilled":false,"icon":"spinner"},"title":"조사","isStrong":false,"note":null,"detail":null,"canStop":true},
                {"id":"run-2","marker":{"kind":"dot","isFilled":false,"icon":"check"},"title":"정리","isStrong":false,"note":null,"detail":null}
            ]}]}"#,
        )
        .unwrap();
        assert!(sections[0].rows[0].can_stop);
        assert!(!sections[0].rows[1].can_stop);
    }

    #[test]
    fn a_stop_names_the_row_as_the_page_reads_it() {
        let written = serde_json::to_string(&StopRequest {
            row_id: "run-1".into(),
        })
        .unwrap();
        assert_eq!(written, r#"{"rowID":"run-1"}"#);
    }
}
