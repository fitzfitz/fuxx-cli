//! curl gets the token and the body in its config on stdin; its reply is read back, errors sorted, the server's
//! clock kept.

use super::*;
use crate::{ChatId, RemoteError, Token};
use frankenstein::TelegramApi;
use frankenstein::methods::GetChatMemberCountParams;
use proptest::prelude::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

const RAW: &str = "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw";

fn token() -> Token {
    Token::parse(RAW).expect("a token")
}

/// curl's own reading of a quoted config value (its `\\`, `\"`, `\n`, `\r`, `\t`).
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

#[test]
fn the_token_never_reaches_argv() {
    assert_eq!(
        CURL_ARGS,
        [
            "-sS",
            "--max-time",
            "35",
            "-K",
            "-",
            "-w",
            "\n%{http_code}\n%header{date}"
        ]
    );
    assert!(CURL_ARGS.iter().all(|a| !a.contains("AAH")));
    let config = json_config(API, &token(), "sendMessage", Some("{}"));
    assert!(config.contains(&format!(
        "url = \"https://api.telegram.org/bot{RAW}/sendMessage\""
    )));
}

proptest! {
    #[test]
    fn curl_config_escapes_the_body(body in "\\PC*", newline in any::<bool>()) {
        let body = if newline { format!("{body}\n\"\\") } else { body };
        prop_assert_eq!(unescape(&escape(&body)), body);
    }
}

#[test]
fn replies_are_read_from_the_end() {
    let out = "{\"ok\":true,\"result\":2}\n200\nMon, 14 Dec 2026 10:00:00 GMT";
    assert_eq!(
        read_reply(out),
        Some((200, Some(1_797_242_400), "{\"ok\":true,\"result\":2}"))
    );
    assert_eq!(read_reply("\n000\n"), Some((0, None, "")));
    assert_eq!(read_reply("garbage"), None);
}

#[test]
fn the_date_header_gives_the_server_clock() {
    assert_eq!(
        http_date("Mon, 14 Dec 2026 10:00:00 GMT"),
        Some(1_797_242_400)
    );
    assert_eq!(http_date("Thu, 01 Jan 1970 00:00:10 GMT"), Some(10));
    assert_eq!(http_date("yesterday"), None);
}

fn error(code: u16, description: &str, parameters: &str) -> RemoteError {
    let body = format!(
        "{{\"ok\":false,\"error_code\":{code},\"description\":\"{description}\"{parameters}}}"
    );
    classify(code, &body)
}

#[test]
fn errors_are_sorted() {
    assert_eq!(error(401, "Unauthorized", ""), RemoteError::TokenRevoked);
    assert_eq!(
        error(
            403,
            "Forbidden: bot was kicked from the supergroup chat",
            ""
        ),
        RemoteError::Kicked
    );
    assert_eq!(
        error(
            400,
            "Bad Request: group chat was upgraded to a supergroup chat",
            ",\"parameters\":{\"migrate_to_chat_id\":-1009}"
        ),
        RemoteError::Moved(ChatId(-1009))
    );
    assert_eq!(
        error(409, "Conflict: terminated by other getUpdates request", ""),
        RemoteError::Conflict
    );
    assert_eq!(
        error(400, "Bad Request: TOPIC_CLOSED", ""),
        RemoteError::ThreadClosed
    );
    assert_eq!(
        error(400, "Bad Request: message thread not found", ""),
        RemoteError::ThreadGone
    );
    assert_eq!(
        error(400, "Bad Request: TOPIC_DELETED", ""),
        RemoteError::ThreadGone
    );
    assert_eq!(
        error(400, "Bad Request: not enough rights to manage topics", ""),
        RemoteError::NotAdmin
    );
    assert_eq!(
        error(
            429,
            "Too Many Requests: retry after 7",
            ",\"parameters\":{\"retry_after\":7}"
        ),
        RemoteError::TooFast { wait: 7 }
    );
    assert_eq!(
        error(400, "Bad Request: chat not found", ""),
        RemoteError::Api {
            code: 400,
            about: "Bad Request: chat not found".into()
        }
    );
    assert_eq!(
        classify(502, "<html>"),
        RemoteError::Api {
            code: 502,
            about: "<html>".into()
        }
    );
}

/// Serves one request on 127.0.0.1 and hands back what curl sent.
fn serve_once(reply: &'static str) -> (String, std::thread::JoinHandle<(String, String)>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let base = format!("http://{}", listener.local_addr().expect("an address"));
    let served = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a connection");
        let mut reader = BufReader::new(stream);
        let mut head = String::new();
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).expect("a line");
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = n.trim().parse().expect("a length");
            }
            if line == "\r\n" {
                break;
            }
            head.push_str(&line);
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).expect("the body");
        let answer = format!(
            "HTTP/1.1 200 OK\r\nDate: Mon, 14 Dec 2026 10:00:00 GMT\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        reader
            .get_mut()
            .write_all(answer.as_bytes())
            .expect("the answer");
        (head, String::from_utf8(body).expect("utf-8"))
    });
    (base, served)
}

#[test]
fn a_real_curl_posts_the_body() {
    let (base, served) = serve_once("{\"ok\":true,\"result\":2}");
    let api = CurlApi::at(&base, token());
    let params = GetChatMemberCountParams::builder()
        .chat_id(-100_123_i64)
        .build();
    let count = api.get_chat_member_count(&params).expect("a count");
    assert_eq!(count.result, 2);
    let (head, body) = served.join().expect("served");
    assert!(
        head.starts_with(&format!("POST /bot{RAW}/getChatMemberCount HTTP/1.1")),
        "{head}"
    );
    assert_eq!(body, "{\"chat_id\":-100123}");
    assert_eq!(api.server_time(), Some(1_797_242_400));
}
