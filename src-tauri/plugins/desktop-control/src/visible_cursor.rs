use crate::{
    commands::DEFAULT_PROGRAM,
    consent::Language,
    sidecar::{Answer, Sidecar},
};
use std::time::Duration;
use tokio::sync::Mutex;

pub const SESSION_VARIABLE: &str = "AGENT_DESKTOP_SESSION";
const LIMIT: Duration = Duration::from_secs(10);
const ACCENT: &str = "#1170E4";

#[derive(Default)]
pub struct VisibleCursor {
    session: Mutex<Option<String>>,
}

impl VisibleCursor {
    pub async fn session(&self, sidecar: Sidecar<'_>, language: Language) -> Option<String> {
        let mut session = self.session.lock().await;
        if session.is_none() {
            *session = started(sidecar, language).await;
        }
        session.clone()
    }

    pub async fn hide(&self, sidecar: Sidecar<'_>) {
        if let Some(session) = self.session.lock().await.take() {
            run(sidecar, &["session", "end", &session], None).await;
        }
    }
}

async fn started(sidecar: Sidecar<'_>, language: Language) -> Option<String> {
    let start = [
        "session",
        "start",
        "--no-trace",
        "--cursor",
        "--name",
        "internkim",
    ];
    let session = session_in(&run(sidecar, &start, None).await);
    let Some(session) = session else {
        eprintln!("the agent's cursor will not be shown: no desktop session started");
        return None;
    };
    let style = [
        "cursor-overlay",
        "enable",
        "--label",
        name_in(language),
        "--accent",
        ACCENT,
    ];
    run(sidecar, &style, Some(&session)).await;
    Some(session)
}

async fn run(sidecar: Sidecar<'_>, arguments: &[&str], session: Option<&str>) -> Answer {
    let arguments: Vec<String> = arguments.iter().map(ToString::to_string).collect();
    sidecar
        .within(session)
        .run(DEFAULT_PROGRAM, &arguments, None, LIMIT)
        .await
}

fn session_in(answer: &Answer) -> Option<String> {
    let Answer::Output { output, .. } = answer else {
        return None;
    };
    let envelope: serde_json::Value = serde_json::from_str(output.trim()).ok()?;
    Some(envelope["data"]["session_id"].as_str()?.to_string())
}

fn name_in(language: Language) -> &'static str {
    match language {
        Language::Ko => "김인턴",
        Language::En => "internkim",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printed(output: &str) -> Answer {
        Answer::Output {
            output: output.to_string(),
            usage: None,
        }
    }

    #[test]
    fn a_started_session_is_read_from_its_envelope_and_a_refusal_names_none() {
        let started = r#"{"version":"2.7","ok":true,"command":"session","data":{"rendered":true,"session_id":"run-1-2-0"}}"#;
        let refused =
            r#"{"version":"2.7","ok":false,"command":"session","error":{"code":"INTERNAL"}}"#;

        assert_eq!(session_in(&printed(started)), Some("run-1-2-0".to_string()));
        assert_eq!(session_in(&printed(refused)), None);
        assert_eq!(session_in(&Answer::refusal("not bundled")), None);
    }
}
