use crate::station::{Outcome, REQUEST_ID_FIELD};
use serde_json::{json, Value};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{process::Command, time::timeout};

pub const COMMAND_FIELD: &str = "command";
pub const EXIT_CODE_FIELD: &str = "exitCode";
pub const STDOUT_FIELD: &str = "stdout";
pub const STDERR_FIELD: &str = "stderr";
const RUN_LIMIT: Duration = Duration::from_secs(110);
const LONGEST_STREAM: usize = 30_000;
const FALLBACK_SHELL: &str = "/bin/sh";

pub async fn answer(work: &Value) -> Outcome {
    answer_within(work, RUN_LIMIT).await
}

async fn answer_within(work: &Value, limit: Duration) -> Outcome {
    let Some(request_id) = work[REQUEST_ID_FIELD].as_str() else {
        return Outcome::NotRun(format!("the work names no {REQUEST_ID_FIELD}"));
    };
    let Some(command) = work[COMMAND_FIELD]
        .as_str()
        .filter(|command| !command.trim().is_empty())
    else {
        return Outcome::NotRun(format!("the work names no {COMMAND_FIELD}"));
    };
    let child = match login_shell(command).spawn() {
        Ok(child) => child,
        Err(error) => {
            return Outcome::NotRun(format!(
                "the shell could not start on this computer: {error}"
            ))
        }
    };
    match timeout(limit, child.wait_with_output()).await {
        Err(_) => Outcome::MayHaveRun(format!(
            "the command ran longer than {} seconds and was stopped",
            limit.as_secs()
        )),
        Ok(Err(error)) => {
            Outcome::MayHaveRun(format!("the command's output could not be read: {error}"))
        }
        Ok(Ok(output)) => Outcome::Answered(json!({
            REQUEST_ID_FIELD: request_id,
            EXIT_CODE_FIELD: output.status.code(),
            STDOUT_FIELD: bounded(&output.stdout),
            STDERR_FIELD: bounded(&output.stderr),
        })),
    }
}

fn login_shell(command: &str) -> Command {
    let mut shell = Command::new(shell_program());
    shell
        .arg("-lc")
        .arg(command)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(home) = home_directory() {
        shell.current_dir(home);
    }
    shell
}

fn shell_program() -> String {
    std::env::var("SHELL")
        .ok()
        .filter(|shell| !shell.trim().is_empty())
        .unwrap_or_else(|| FALLBACK_SHELL.to_string())
}

fn home_directory() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn bounded(stream: &[u8]) -> String {
    let text = String::from_utf8_lossy(stream);
    let length = text.chars().count();
    if length <= LONGEST_STREAM {
        return text.into_owned();
    }
    let kept: String = text.chars().take(LONGEST_STREAM).collect();
    format!(
        "{kept}\n[{} more characters not shown]",
        length - LONGEST_STREAM
    )
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use tauri::async_runtime::block_on;

    fn work(command: &str) -> Value {
        json!({ REQUEST_ID_FIELD: "request-1", COMMAND_FIELD: command })
    }

    #[test]
    fn a_command_answers_its_exit_code_and_both_streams() {
        let answered = block_on(answer(&work("printf out; printf err >&2; exit 3")));

        assert_eq!(
            answered,
            Outcome::Answered(
                json!({ "requestID": "request-1", "exitCode": 3, "stdout": "out", "stderr": "err" })
            )
        );
    }

    #[test]
    fn a_command_runs_in_the_home_directory() {
        let Outcome::Answered(answered) = block_on(answer(&work("pwd"))) else {
            panic!("pwd did not answer");
        };

        let home = std::env::var("HOME").expect("a test machine has a home");
        assert_eq!(
            answered["stdout"].as_str().map(str::trim),
            Some(home.as_str())
        );
    }

    #[test]
    fn work_without_a_command_is_not_run() {
        let answered = block_on(answer(
            &json!({ REQUEST_ID_FIELD: "request-1", COMMAND_FIELD: "  " }),
        ));

        assert_eq!(
            answered,
            Outcome::NotRun("the work names no command".to_string())
        );
    }

    #[test]
    fn a_command_that_outlasts_its_limit_may_have_run() {
        let answered = block_on(answer_within(&work("sleep 5"), Duration::from_millis(200)));

        assert!(matches!(answered, Outcome::MayHaveRun(_)), "{answered:?}");
    }

    #[test]
    fn a_long_output_is_cut_and_says_how_much_was_left_out() {
        let cut = bounded("가".repeat(LONGEST_STREAM + 5).as_bytes());

        assert!(
            cut.ends_with("[5 more characters not shown]"),
            "{}",
            &cut[cut.len() - 40..]
        );
    }
}
