use crate::{
    capabilities::{BROWSER_STATION, DESKTOP_STATION, SHELL},
    commands::NOT_ALLOWED,
    shell,
    station::{Outcome, Station, ERROR_FIELD, REQUEST_ID_FIELD},
};
use serde_json::{json, Value};

pub async fn answer(
    is_allowed: bool,
    station: Option<&Station>,
    needs: &str,
    work: &Value,
) -> Result<Value, String> {
    match outcome_of(is_allowed, station, needs, work).await {
        Outcome::Answered(answer) => Ok(answer),
        Outcome::NotRun(reason) => {
            Ok(json!({ REQUEST_ID_FIELD: work[REQUEST_ID_FIELD], ERROR_FIELD: reason }))
        }
        Outcome::MayHaveRun(reason) => Err(reason),
    }
}

async fn outcome_of(
    is_allowed: bool,
    station: Option<&Station>,
    needs: &str,
    work: &Value,
) -> Outcome {
    if !is_allowed {
        return Outcome::NotRun(NOT_ALLOWED.to_string());
    }
    if cfg!(unix) && needs == SHELL {
        return shell::answer(work).await;
    }
    match station {
        Some(station) if [BROWSER_STATION, DESKTOP_STATION].contains(&needs) => {
            station.answer(work).await
        }
        _ => Outcome::NotRun(format!("this computer does not run {needs:?}")),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::station::tests::{request, FakeStation};
    use tauri::async_runtime::block_on;

    #[test]
    fn browser_and_desktop_work_is_answered_with_the_stations_line() {
        block_on(async {
            let fake = FakeStation::bundled();
            let work = request("request-1", "snapshot");

            let station = fake.station();
            for needs in [BROWSER_STATION, DESKTOP_STATION] {
                let answered = answer(true, Some(&station), needs, &work).await;

                assert_eq!(answered, Ok(work.clone()), "{needs}");
            }
        });
    }

    #[test]
    fn work_that_needs_the_shell_is_run_by_the_persons_shell_and_only_once_they_allowed_it() {
        block_on(async {
            let work = json!({ "requestID": "request-1", "command": "printf hi" });

            let answered = answer(true, None, SHELL, &work).await;
            let disallowed = answer(false, None, SHELL, &work).await;

            assert_eq!(
                answered,
                Ok(
                    json!({ "requestID": "request-1", "exitCode": 0, "stdout": "hi", "stderr": "" })
                )
            );
            assert_eq!(
                disallowed,
                Ok(json!({ "requestID": "request-1", "error": NOT_ALLOWED }))
            );
        });
    }

    #[test]
    fn work_this_computer_cannot_run_is_answered_as_not_run_without_starting_anything() {
        block_on(async {
            let fake = FakeStation::bundled();
            let station = fake.station();
            let work = request("request-1", "snapshot");

            let unknown = answer(true, Some(&station), "a-spreadsheet", &work).await;
            let disallowed = answer(false, Some(&station), BROWSER_STATION, &work).await;
            let unbundled = answer(true, None, BROWSER_STATION, &work).await;

            assert_eq!(
                unknown,
                Ok(
                    json!({ "requestID": "request-1", "error": "this computer does not run \"a-spreadsheet\"" })
                )
            );
            assert_eq!(
                disallowed,
                Ok(json!({ "requestID": "request-1", "error": NOT_ALLOWED }))
            );
            assert_eq!(
                unbundled,
                Ok(
                    json!({ "requestID": "request-1", "error": "this computer does not run \"browser-station\"" })
                )
            );
            assert_eq!(fake.starts(), 0);
        });
    }

    #[test]
    fn work_the_station_may_have_run_is_an_error_rather_than_an_answer() {
        block_on(async {
            let fake = FakeStation::bundled();

            let ended = answer(
                true,
                Some(&fake.station()),
                BROWSER_STATION,
                &request("request-1", "die"),
            )
            .await;

            assert_eq!(
                ended,
                Err("the station ended before it answered".to_string())
            );
        });
    }
}
