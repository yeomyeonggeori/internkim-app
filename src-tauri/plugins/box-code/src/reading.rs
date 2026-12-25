use crate::address::{quickest_first, BoxAddress};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

const PAIRING_CODE_PATH: &str = "/pairing-code";
const TIMEOUT: Duration = Duration::from_secs(3);
const LONGEST_ANSWER: u64 = 8 * 1024;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "reason")]
pub enum ReadFailure {
    Unreachable { detail: String },
    NoCodeNow,
    TooOldToAnswer,
    AnotherBox,
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    NetworkRefused,
}

impl ReadFailure {
    fn unreachable(detail: impl std::fmt::Display) -> Self {
        Self::Unreachable { detail: detail.to_string() }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    public_key: String,
    code: String,
}

pub fn read_code(addresses: &[String], public_key: &str) -> Result<String, ReadFailure> {
    let mut failure = ReadFailure::unreachable("the box named no address on this network");
    for address in quickest_first(addresses) {
        match read_from(&address, public_key) {
            Ok(code) => return Ok(code),
            Err(next) => failure = told_more_by(failure, next),
        }
    }
    Err(failure)
}

fn told_more_by(kept: ReadFailure, next: ReadFailure) -> ReadFailure {
    match next {
        ReadFailure::Unreachable { .. } if !matches!(kept, ReadFailure::Unreachable { .. }) => kept,
        _ => next,
    }
}

fn read_from(address: &BoxAddress, public_key: &str) -> Result<String, ReadFailure> {
    let sockets = address.sockets_on_this_network().map_err(ReadFailure::unreachable)?;
    let mut failure = ReadFailure::unreachable(format!("{} is not on this network", address.host));
    for socket in sockets {
        match ask(&socket, &address.host) {
            Ok(answer) => return code_in(&answer, public_key),
            Err(error) => failure = ReadFailure::unreachable(error),
        }
    }
    Err(failure)
}

fn ask(socket: &SocketAddr, host: &str) -> io::Result<String> {
    let mut connection = TcpStream::connect_timeout(socket, TIMEOUT)?;
    connection.set_read_timeout(Some(TIMEOUT))?;
    connection.set_write_timeout(Some(TIMEOUT))?;
    let request = format!("GET {PAIRING_CODE_PATH} HTTP/1.0\r\nHost: {host}:{}\r\n\r\n", socket.port());
    connection.write_all(request.as_bytes())?;
    let mut answer = String::new();
    connection.take(LONGEST_ANSWER).read_to_string(&mut answer)?;
    Ok(answer)
}

fn code_in(answer: &str, public_key: &str) -> Result<String, ReadFailure> {
    let (head, body) = answer.split_once("\r\n\r\n").ok_or(ReadFailure::TooOldToAnswer)?;
    match head.split_whitespace().nth(1) {
        Some("200") => {}
        Some("503") => return Err(ReadFailure::NoCodeNow),
        _ => return Err(ReadFailure::TooOldToAnswer),
    }
    let shown: Shown = serde_json::from_str(body).map_err(|_| ReadFailure::TooOldToAnswer)?;
    if shown.public_key != public_key {
        return Err(ReadFailure::AnotherBox);
    }
    Ok(shown.code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    const SHOWN: &str = "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{\"publicKey\":\"KEY\",\"code\":\"ABCD-EFGH\",\"expiresAt\":\"2026-12-24T10:00:00Z\"}\n";

    #[test]
    fn a_code_is_taken_only_from_the_box_that_was_asked_for() {
        assert_eq!(code_in(SHOWN, "KEY"), Ok("ABCD-EFGH".into()));
        assert_eq!(code_in(SHOWN, "OTHER"), Err(ReadFailure::AnotherBox));
    }

    #[test]
    fn a_box_without_a_code_and_an_earlier_box_are_told_apart() {
        assert_eq!(code_in("HTTP/1.0 503 Service Unavailable\r\n\r\nno code", "KEY"), Err(ReadFailure::NoCodeNow));
        assert_eq!(code_in("HTTP/1.0 404 Not Found\r\n\r\n404", "KEY"), Err(ReadFailure::TooOldToAnswer));
        assert_eq!(code_in("nonsense", "KEY"), Err(ReadFailure::TooOldToAnswer));
    }

    #[test]
    fn the_box_is_asked_over_the_network_by_the_name_it_announced() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = listener.local_addr().unwrap();
        let box_side = std::thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            let mut request = [0; 512];
            let length = connection.read(&mut request).unwrap();
            connection.write_all(SHOWN.as_bytes()).unwrap();
            String::from_utf8_lossy(&request[..length]).into_owned()
        });
        assert_eq!(ask(&socket, "kimmini.local").unwrap(), SHOWN);
        let request = box_side.join().unwrap();
        assert!(request.starts_with("GET /pairing-code HTTP/1.0\r\n"), "{request}");
        assert!(request.contains(&format!("Host: kimmini.local:{}", socket.port())), "{request}");
    }

    #[test]
    fn an_unreachable_second_address_does_not_hide_what_the_first_said() {
        let kept = told_more_by(ReadFailure::NoCodeNow, ReadFailure::unreachable("timed out"));
        assert_eq!(kept, ReadFailure::NoCodeNow);
    }

    #[test]
    fn a_failure_reaches_the_page_under_its_reason() {
        let told = serde_json::to_value(ReadFailure::unreachable("timed out")).unwrap();
        assert_eq!(told, serde_json::json!({ "reason": "unreachable", "detail": "timed out" }));
        assert_eq!(serde_json::to_value(ReadFailure::TooOldToAnswer).unwrap(), serde_json::json!({ "reason": "tooOldToAnswer" }));
    }
}
