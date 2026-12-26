use serde_json::Value;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, PoisonError},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::{oneshot, Mutex},
    time::timeout,
};

pub const REQUEST_ID_FIELD: &str = "requestID";
pub const ERROR_FIELD: &str = "error";
const STOP_LIMIT: Duration = Duration::from_secs(20);
const PROGRAM: &str = "internkim-browser-station";
const MOLI: &str = "moli";
const AGENT_BROWSER: &str = "agent-browser";
const AGENT_DESKTOP: &str = "agent-desktop";
const ANSWER_LIMIT: Duration = Duration::from_secs(115);

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Answered(Value),
    NotRun(String),
    MayHaveRun(String),
}

pub struct StationProgram {
    pub station: PathBuf,
    pub moli: PathBuf,
    pub chrome: Option<PathBuf>,
    pub agent_browser: PathBuf,
    pub agent_desktop: PathBuf,
    pub state_directory: PathBuf,
}

impl StationProgram {
    pub fn bundled(directory: &Path, state_directory: PathBuf) -> Self {
        Self {
            station: directory.join(executable_name(PROGRAM)),
            moli: directory.join(executable_name(MOLI)),
            chrome: installed_chrome(),
            agent_browser: directory.join(executable_name(AGENT_BROWSER)),
            agent_desktop: directory.join(executable_name(AGENT_DESKTOP)),
            state_directory,
        }
    }

    fn is_runnable(&self) -> bool {
        [
            &self.station,
            &self.moli,
            &self.agent_browser,
            &self.agent_desktop,
        ]
        .into_iter()
        .all(|program| is_executable(program))
    }

    fn spawn(&self) -> std::io::Result<Child> {
        let mut command = Command::new(&self.station);
        command
            .arg("--state-directory")
            .arg(&self.state_directory)
            .arg("--moli")
            .arg(&self.moli);
        if let Some(chrome) = &self.chrome {
            command.arg("--chrome").arg(chrome);
        }
        command
            .arg("--agent-browser")
            .arg(&self.agent_browser)
            .arg("--agent-desktop")
            .arg(&self.agent_desktop)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
    }
}

type Waiting = HashMap<String, oneshot::Sender<Value>>;

struct Answers {
    waiting: std::sync::Mutex<Option<Waiting>>,
}

impl Answers {
    fn expecting_none() -> Self {
        Self {
            waiting: std::sync::Mutex::new(Some(Waiting::new())),
        }
    }

    fn waiting(&self) -> std::sync::MutexGuard<'_, Option<Waiting>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn expect(&self, request_id: &str) -> Option<oneshot::Receiver<Value>> {
        let (answered, answer) = oneshot::channel();
        self.waiting()
            .as_mut()?
            .insert(request_id.to_string(), answered);
        Some(answer)
    }

    fn give_up(&self, request_id: &str) {
        if let Some(waiting) = self.waiting().as_mut() {
            waiting.remove(request_id);
        }
    }

    fn settle(&self, answer: Value) {
        let waiting = request_id_of(&answer)
            .and_then(|request_id| self.waiting().as_mut()?.remove(request_id));
        if let Some(answered) = waiting {
            let _ = answered.send(answer);
        }
    }

    fn can_come(&self) -> bool {
        self.waiting().is_some()
    }

    fn end(&self) {
        self.waiting().take();
    }
}

struct Process {
    child: Child,
    input: Option<ChildStdin>,
    answers: Arc<Answers>,
}

pub struct Station {
    program: StationProgram,
    answer_limit: Duration,
    stop_limit: Duration,
    process: Mutex<Option<Process>>,
}

impl Station {
    pub fn new(program: StationProgram) -> Self {
        Self {
            program,
            answer_limit: ANSWER_LIMIT,
            stop_limit: STOP_LIMIT,
            process: Mutex::new(None),
        }
    }

    pub fn is_runnable(&self) -> bool {
        self.program.is_runnable()
    }

    pub async fn answer(&self, request: &Value) -> Outcome {
        let Some(request_id) = request_id_of(request) else {
            return Outcome::NotRun(format!("the work names no {REQUEST_ID_FIELD}"));
        };
        let (answers, answer) = match self.ask(request_id, request).await {
            Ok(asked) => asked,
            Err(reason) => return Outcome::NotRun(reason),
        };
        match timeout(self.answer_limit, answer).await {
            Ok(Ok(answer)) => Outcome::Answered(answer),
            Ok(Err(_)) => Outcome::MayHaveRun("the station ended before it answered".to_string()),
            Err(_) => {
                answers.give_up(request_id);
                Outcome::MayHaveRun(format!(
                    "the station gave no answer within {} seconds",
                    self.answer_limit.as_secs()
                ))
            }
        }
    }

    async fn ask(
        &self,
        request_id: &str,
        request: &Value,
    ) -> Result<(Arc<Answers>, oneshot::Receiver<Value>), String> {
        let mut running = self.process.lock().await;
        if !running.as_mut().is_some_and(Process::is_alive) {
            *running = Some(self.start().map_err(|error| {
                format!("the station could not start on this computer: {error}")
            })?);
        }
        let not_taken = |reason: String| format!("the station did not take the request: {reason}");
        let process = running
            .as_mut()
            .ok_or_else(|| not_taken("it is not running".to_string()))?;
        let answer = process
            .answers
            .expect(request_id)
            .ok_or_else(|| not_taken("it has ended".to_string()))?;
        if let Err(error) = process.send(request).await {
            process.answers.give_up(request_id);
            return Err(not_taken(error.to_string()));
        }
        Ok((Arc::clone(&process.answers), answer))
    }

    pub async fn stop(&self) {
        let Some(mut process) = self.process.lock().await.take() else {
            return;
        };
        drop(process.input.take());
        if timeout(self.stop_limit, process.child.wait())
            .await
            .is_err()
        {
            eprintln!(
                "the station did not stop within {} seconds of its input closing, so it was killed",
                self.stop_limit.as_secs()
            );
            let _ = process.child.kill().await;
        }
    }

    fn start(&self) -> std::io::Result<Process> {
        let mut child = self.program.spawn()?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(std::io::Error::other(
                "the station's input and output were not piped",
            ));
        };
        let answers = Arc::new(Answers::expecting_none());
        tauri::async_runtime::spawn(hand_out(output, Arc::clone(&answers)));
        Ok(Process {
            child,
            input: Some(input),
            answers,
        })
    }
}

impl Process {
    fn is_alive(&mut self) -> bool {
        self.answers.can_come() && matches!(self.child.try_wait(), Ok(None))
    }

    async fn send(&mut self, request: &Value) -> std::io::Result<()> {
        let input = self
            .input
            .as_mut()
            .ok_or_else(|| std::io::Error::other("its input is closed"))?;
        input.write_all(format!("{request}\n").as_bytes()).await
    }
}

async fn hand_out(output: ChildStdout, answers: Arc<Answers>) {
    let mut lines = BufReader::new(output).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        match serde_json::from_str(&line) {
            Ok(answer) => answers.settle(answer),
            Err(error) => {
                eprintln!("the station answered a line that is not JSON: {error}");
                break;
            }
        }
    }
    answers.end();
}

fn request_id_of(document: &Value) -> Option<&str> {
    document.get(REQUEST_ID_FIELD)?.as_str()
}

const CHROME_IN_AN_APPLICATIONS_FOLDER: &str = "Google Chrome.app/Contents/MacOS/Google Chrome";

fn installed_chrome() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let home_applications =
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Applications"));
    chrome_among(
        [Some(PathBuf::from("/Applications")), home_applications]
            .into_iter()
            .flatten(),
    )
}

fn chrome_among(folders: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    folders
        .into_iter()
        .map(|folder| folder.join(CHROME_IN_AN_APPLICATIONS_FOLDER))
        .find(|candidate| is_executable(candidate))
}

fn executable_name(program: &str) -> String {
    format!("{program}{}", std::env::consts::EXE_SUFFIX)
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

#[cfg(all(test, unix))]
pub mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
    };
    use tauri::async_runtime::block_on;

    pub const FAKE_STATION: &str = r#"#!/bin/sh
here="$(dirname "$0")"
printf '%s\n' "$@" > "$here/arguments"
echo $$ > "$here/pid"
echo started >> "$here/starts"
while IFS= read -r line; do
  case "$line" in
    *'"die"'*) exit 3 ;;
    *'"linger"'*) sleep 2 ;;
    *'"earlier"'*) echo '{"requestID":"an-earlier-request"}' ;;
    *'"hold"'*) held="$line"; continue ;;
    *'"release"'*) printf '%s\n' "$line"; line="$held" ;;
  esac
  printf '%s\n' "$line"
  case "$line" in *'"leave"'*) exit 0 ;; esac
done
sleep "$(cat "$here/stop-seconds" 2>/dev/null || echo 0)"
touch "$here/closed" 2>/dev/null
"#;

    static FAKES_MADE: AtomicUsize = AtomicUsize::new(0);

    impl Station {
        fn answering_within(self, answer_limit: Duration) -> Self {
            Self {
                answer_limit,
                ..self
            }
        }

        fn stopping_within(self, stop_limit: Duration) -> Self {
            Self { stop_limit, ..self }
        }
    }

    pub struct FakeStation {
        directory: PathBuf,
    }

    impl Drop for FakeStation {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.directory);
        }
    }

    impl FakeStation {
        pub fn bundled() -> Self {
            let made = FAKES_MADE.fetch_add(1, Ordering::Relaxed);
            let directory = std::env::temp_dir().join(format!(
                "desktop-control-station-{}-{made}",
                std::process::id()
            ));
            fs::create_dir_all(&directory).unwrap();
            for (name, script) in [
                (PROGRAM, FAKE_STATION),
                (MOLI, ""),
                (AGENT_BROWSER, ""),
                (AGENT_DESKTOP, ""),
            ] {
                place_executable(&directory.join(name), script);
            }
            Self { directory }
        }

        pub fn program(&self) -> StationProgram {
            StationProgram {
                chrome: None,
                ..StationProgram::bundled(&self.directory, self.directory.join("browsers"))
            }
        }

        pub fn station(&self) -> Station {
            Station::new(self.program())
        }

        pub fn starts(&self) -> usize {
            self.read("starts").lines().count()
        }

        fn stops_after(&self, seconds: u64) {
            fs::write(self.directory.join("stop-seconds"), seconds.to_string()).unwrap();
        }

        fn is_running(&self) -> bool {
            let pid = self.read("pid");
            std::process::Command::new("kill")
                .args(["-0", pid.trim()])
                .status()
                .is_ok_and(|status| status.success())
        }

        pub fn has_closed(&self) -> bool {
            self.directory.join("closed").exists()
        }

        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.directory.join(name)).unwrap_or_default()
        }
    }

    pub fn place_executable(path: &Path, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        fs::write(path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    pub fn request(request_id: &str, command: &str) -> Value {
        json!({ "requestID": request_id, "requester": "sample@example.com", "kind": "read", "commands": [[command]] })
    }

    #[test]
    fn starts_once_with_the_bundled_programs_and_answers_each_request_by_its_identifier() {
        block_on(async {
            let fake = FakeStation::bundled();
            let station = fake.station();
            let first = request("request-1", "snapshot");
            let second = request("request-2", "earlier");

            assert_eq!(station.answer(&first).await, Outcome::Answered(first));
            assert_eq!(station.answer(&second).await, Outcome::Answered(second));
            assert_eq!(fake.starts(), 1);
            let directory = fake.directory.display();
            assert_eq!(
                fake.read("arguments"),
                format!("--state-directory\n{directory}/browsers\n--moli\n{directory}/moli\n--agent-browser\n{directory}/agent-browser\n--agent-desktop\n{directory}/agent-desktop\n")
            );
        });
    }

    #[test]
    fn hands_the_station_a_chrome_it_finds_so_the_agents_browser_is_a_window_of_it() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let fake = FakeStation::bundled();
        let folder = fake.directory.join("Applications");
        let chrome = folder.join(CHROME_IN_AN_APPLICATIONS_FOLDER);
        fs::create_dir_all(chrome.parent().unwrap()).unwrap();
        fs::write(&chrome, "").unwrap();
        fs::set_permissions(&chrome, fs::Permissions::from_mode(0o755)).unwrap();

        assert_eq!(
            chrome_among([fake.directory.join("nowhere"), folder.clone()]),
            Some(chrome.clone())
        );
        assert_eq!(chrome_among([fake.directory.join("nowhere")]), None);

        block_on(async {
            let station = Station::new(StationProgram {
                chrome: Some(chrome.clone()),
                ..fake.program()
            });
            let asked = request("request-1", "snapshot");
            assert_eq!(station.answer(&asked).await, Outcome::Answered(asked));
            let directory = fake.directory.display();
            assert_eq!(
                fake.read("arguments"),
                format!("--state-directory\n{directory}/browsers\n--moli\n{directory}/moli\n--chrome\n{}\n--agent-browser\n{directory}/agent-browser\n--agent-desktop\n{directory}/agent-desktop\n", chrome.display())
            );
        });
    }

    #[test]
    fn answers_a_request_while_an_earlier_one_still_runs() {
        block_on(async {
            let fake = FakeStation::bundled();
            let station = Arc::new(fake.station());
            let long = request("request-1", "hold");
            let aside = request("request-2", "release");
            let running = {
                let (station, long) = (Arc::clone(&station), long.clone());
                tauri::async_runtime::spawn(async move { station.answer(&long).await })
            };
            tokio::time::sleep(Duration::from_millis(200)).await;

            assert_eq!(station.answer(&aside).await, Outcome::Answered(aside));
            assert_eq!(running.await.unwrap(), Outcome::Answered(long));
            assert_eq!(fake.starts(), 1);
        });
    }

    #[test]
    fn closes_its_input_to_stop_and_waits_for_it_to_end() {
        block_on(async {
            let fake = FakeStation::bundled();
            let station = fake.station();
            station.answer(&request("request-1", "snapshot")).await;

            station.stop().await;

            assert!(fake.has_closed());
        });
    }

    #[test]
    fn quitting_while_a_request_runs_closes_the_input_and_waits_for_the_station_to_stop() {
        block_on(async {
            let fake = FakeStation::bundled();
            fake.stops_after(1);
            let station = std::sync::Arc::new(fake.station());
            let lingering = request("request-1", "linger");

            let stopping = {
                let station = std::sync::Arc::clone(&station);
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    station.stop().await;
                })
            };
            let answered = station.answer(&lingering).await;
            stopping.await.unwrap();

            assert_eq!(answered, Outcome::Answered(lingering));
            assert!(fake.has_closed());
            assert!(!fake.is_running());
        });
    }

    #[test]
    fn a_station_that_does_not_stop_within_the_bound_is_killed() {
        block_on(async {
            let fake = FakeStation::bundled();
            fake.stops_after(30);
            let station = fake.station().stopping_within(Duration::from_millis(300));
            station.answer(&request("request-1", "snapshot")).await;

            let started = std::time::Instant::now();
            station.stop().await;

            assert!(started.elapsed() < Duration::from_secs(5));
            assert!(!fake.is_running());
            assert!(!fake.has_closed());
        });
    }

    #[test]
    fn a_station_that_ends_mid_request_may_have_run_it_and_the_next_request_starts_another() {
        block_on(async {
            let fake = FakeStation::bundled();
            let station = fake.station();

            let ended = station.answer(&request("request-1", "die")).await;
            let next = request("request-2", "snapshot");

            assert_eq!(
                ended,
                Outcome::MayHaveRun("the station ended before it answered".to_string())
            );
            assert_eq!(station.answer(&next).await, Outcome::Answered(next));
            assert_eq!(fake.starts(), 2);
        });
    }

    #[test]
    fn a_station_that_ended_between_requests_is_started_again_for_the_next() {
        block_on(async {
            let fake = FakeStation::bundled();
            let station = fake.station();
            let last = request("request-1", "leave");
            let next = request("request-2", "snapshot");

            assert_eq!(station.answer(&last).await, Outcome::Answered(last));
            tokio::time::sleep(Duration::from_millis(200)).await;

            assert_eq!(station.answer(&next).await, Outcome::Answered(next));
            assert_eq!(fake.starts(), 2);
        });
    }

    #[test]
    fn an_answer_too_late_may_have_run_and_is_not_taken_for_the_next_one() {
        block_on(async {
            let fake = FakeStation::bundled();
            let station = fake.station().answering_within(Duration::from_millis(300));
            let next = request("request-2", "snapshot");

            let late = station.answer(&request("request-1", "linger")).await;
            let station = station.answering_within(Duration::from_secs(10));

            assert!(matches!(late, Outcome::MayHaveRun(_)));
            assert_eq!(station.answer(&next).await, Outcome::Answered(next));
            assert_eq!(fake.starts(), 1);
        });
    }

    #[test]
    fn a_station_that_cannot_start_ran_nothing() {
        block_on(async {
            let fake = FakeStation::bundled();
            fs::remove_file(fake.directory.join(PROGRAM)).unwrap();

            let outcome = fake
                .station()
                .answer(&request("request-1", "snapshot"))
                .await;

            assert!(
                matches!(outcome, Outcome::NotRun(reason) if reason.starts_with("the station could not start"))
            );
        });
    }

    #[test]
    fn runs_only_when_the_station_moli_and_agent_browser_are_all_executable() {
        let fake = FakeStation::bundled();
        assert!(fake.program().is_runnable());
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(fake.directory.join(MOLI), fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!fake.program().is_runnable());
        fs::remove_file(fake.directory.join(MOLI)).unwrap();
        assert!(!fake.program().is_runnable());
    }
}
