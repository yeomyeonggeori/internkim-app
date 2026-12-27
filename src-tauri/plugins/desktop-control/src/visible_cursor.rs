use crate::{
    commands::DEFAULT_PROGRAM,
    consent::Language,
    sidecar::{Answer, Sidecar},
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::Mutex;

pub const SESSION_VARIABLE: &str = "AGENT_DESKTOP_SESSION";
const LIMIT: Duration = Duration::from_secs(10);
const ACCENT: &str = "#0E59B3";
const CURSOR_IMAGE: &[u8] = include_bytes!("../icons/agent-cursor.png");
const CURSOR_IMAGE_FILE: &str = "agent-cursor.png";
const CURSOR_SIZE: &str = "0.5";
const CURSOR_HOTSPOT: &str = "7,5";

const CURSOR_TRAVEL_MILLISECONDS: &str = "40,80";
const OVERLAY_HIDDEN: [&str; 2] = ["cursor-overlay", "disable"];

#[derive(Clone, Copy)]
pub struct CursorLook<'a> {
    pub language: Language,
    pub image_directory: Option<&'a Path>,
    pub is_hidden: bool,
}

struct Session {
    name: String,
    is_cursor_hidden: bool,
}

#[derive(Default)]
pub struct VisibleCursor {
    session: Mutex<Option<Session>>,
}

impl VisibleCursor {
    pub async fn session(&self, sidecar: Sidecar<'_>, look: CursorLook<'_>) -> Option<String> {
        let mut session = self.session.lock().await;
        if session.is_none() {
            *session = started(sidecar).await;
        }
        let session = session.as_mut()?;
        session.draw(sidecar, look).await;
        Some(session.name.clone())
    }

    pub async fn redraw(&self, sidecar: Sidecar<'_>, look: CursorLook<'_>) {
        if let Some(session) = self.session.lock().await.as_mut() {
            session.draw(sidecar, look).await;
        }
    }

    pub async fn end(&self, sidecar: Sidecar<'_>) {
        if let Some(session) = self.session.lock().await.take() {
            run(sidecar, &["session", "end", &session.name], None).await;
        }
    }
}

impl Session {
    async fn draw(&mut self, sidecar: Sidecar<'_>, look: CursorLook<'_>) {
        if self.is_cursor_hidden == look.is_hidden {
            return;
        }
        let overlay = overlay_of(look);
        let overlay: Vec<&str> = overlay.iter().map(String::as_str).collect();
        run(sidecar, &overlay, Some(&self.name)).await;
        self.is_cursor_hidden = look.is_hidden;
    }
}

const SESSION_START: [&str; 5] = ["session", "start", "--no-trace", "--name", "internkim"];

async fn started(sidecar: Sidecar<'_>) -> Option<Session> {
    let name = session_in(&run(sidecar, &SESSION_START, None).await);
    if name.is_none() {
        eprintln!("the agent's cursor will not be shown: no desktop session started");
    }
    name.map(|name| Session {
        name,
        is_cursor_hidden: true,
    })
}

fn overlay_of(look: CursorLook<'_>) -> Vec<String> {
    if look.is_hidden {
        return OVERLAY_HIDDEN.map(String::from).to_vec();
    }
    let image = look.image_directory.and_then(placed_image);
    overlay_with_its_name(look.language, image.as_deref())
}

fn overlay_with_its_name(language: Language, image: Option<&Path>) -> Vec<String> {
    let mut arguments: Vec<String> = [
        "cursor-overlay",
        "enable",
        "--label",
        name_in(language),
        "--accent",
        ACCENT,
        "--travel-ms",
        CURSOR_TRAVEL_MILLISECONDS,
    ]
    .map(String::from)
    .to_vec();
    if let Some(image) = image {
        arguments.extend([
            "--image".to_string(),
            image.display().to_string(),
            "--size".to_string(),
            CURSOR_SIZE.to_string(),
            "--hotspot".to_string(),
            CURSOR_HOTSPOT.to_string(),
        ]);
    }
    arguments
}

fn placed_image(directory: &Path) -> Option<PathBuf> {
    let path = directory.join(CURSOR_IMAGE_FILE);
    if fs::read(&path).ok().as_deref() == Some(CURSOR_IMAGE) {
        return Some(path);
    }
    let placed = fs::create_dir_all(directory).and_then(|()| fs::write(&path, CURSOR_IMAGE));
    if let Err(error) = placed {
        eprintln!(
            "the agent's cursor keeps agent-desktop's arrow: {}: {error}",
            path.display()
        );
        return None;
    }
    Some(path)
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
    fn the_cursor_is_first_shown_with_the_agents_name_and_never_without_one() {
        assert!(
            !SESSION_START.contains(&"--cursor"),
            "a session started with its cursor shows agent-desktop's own greeting until a label arrives"
        );
        let overlay = overlay_with_its_name(Language::Ko, None);
        assert_eq!(
            &overlay[..4],
            &["cursor-overlay", "enable", "--label", "김인턴"]
        );
    }

    #[test]
    fn a_hidden_cursor_is_turned_off_and_a_shown_one_is_drawn_again() {
        let look = CursorLook {
            language: Language::En,
            image_directory: None,
            is_hidden: true,
        };

        assert_eq!(overlay_of(look), ["cursor-overlay", "disable"]);
        let shown = overlay_of(CursorLook {
            is_hidden: false,
            ..look
        });
        assert_eq!(shown[..2], ["cursor-overlay", "enable"]);
    }

    #[test]
    fn the_cursor_is_drawn_from_internkims_own_image_once_it_is_placed() {
        let directory = std::env::temp_dir().join(format!("agent-cursor-{}", std::process::id()));
        fs::create_dir_all(&directory).expect("a temporary directory");
        fs::write(directory.join(CURSOR_IMAGE_FILE), b"an older picture").expect("a stale copy");

        let placed = placed_image(&directory).expect("the image is placed");
        let overlay = overlay_with_its_name(Language::Ko, Some(&placed));

        assert_eq!(fs::read(&placed).ok().as_deref(), Some(CURSOR_IMAGE));
        let image_at = overlay
            .iter()
            .position(|argument| argument == "--image")
            .expect("an image is named");
        assert_eq!(overlay[image_at + 1], placed.display().to_string());
        fs::remove_dir_all(&directory).ok();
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
