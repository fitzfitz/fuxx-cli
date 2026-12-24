//! Discord's REST on curl: the token only in the `Authorization` header line of curl's stdin config; failures sorted.

use super::*;
use crate::{ChatKind, RemoteError, Token};
use serde_json::json;
use std::path::Path;

const SECRET: &str = "MTEx.GaBcDe.abcdefghijklmnopqrstuvwxyz0123456789ABCD";

fn token() -> Token {
    Token::parse(ChatKind::Discord, SECRET).expect("a token")
}

#[test]
fn the_token_is_only_in_the_authorization_header() {
    let body = json!({"content": "hi \"there\"\n"});
    let json = config(
        API,
        &token(),
        "POST",
        "/channels/4000/messages",
        Some(&body),
        None,
    );
    let lines: Vec<&str> = json.lines().filter(|l| l.contains(SECRET)).collect();
    assert_eq!(
        lines,
        [format!("header = \"Authorization: Bot {SECRET}\"").as_str()]
    );
    assert!(json.contains("url = \"https://discord.com/api/v10/channels/4000/messages\""));
    assert!(json.contains("request = \"POST\""));
    assert!(json.contains("header = \"Content-Type: application/json\""));
    assert!(json.contains("header = \"User-Agent: DiscordBot"));
    let file = config(
        API,
        &token(),
        "POST",
        "/channels/4000/messages",
        Some(&body),
        Some(("output.md", Path::new("/x/output.md"))),
    );
    assert!(file.contains("form-string = \"payload_json="));
    assert!(file.contains("form = \"files[0]=@/x/output.md;filename=output.md\""));
    assert!(!file.contains("Content-Type: application/json"));
}

#[test]
fn failures_are_sorted() {
    let e = |status: u16, body: serde_json::Value| {
        classify(status, &body.to_string(), "Manage Threads")
    };
    assert_eq!(e(401, json!({"code": 0})), RemoteError::TokenRevoked);
    assert_eq!(
        e(403, json!({"code": 50013})),
        RemoteError::MissingPermission("Manage Threads".into())
    );
    assert_eq!(
        e(403, json!({"code": 50001})),
        RemoteError::MissingPermission("View Channel".into())
    );
    assert_eq!(e(404, json!({"code": 10003})), RemoteError::ThreadGone);
    assert_eq!(
        e(429, json!({"retry_after": 1.2})),
        RemoteError::TooFast { wait: 2 }
    );
    assert_eq!(e(502, json!({})), RemoteError::Offline);
    assert!(matches!(
        e(400, json!({"code": 50035, "message": "Invalid Form Body"})),
        RemoteError::Api { code: 400, .. }
    ));
    assert_eq!(code_of(&json!({"code": 50083}).to_string()), Some(50_083));
}

#[test]
fn the_clock_offset_is_taken_when_the_answer_arrives() {
    let rest = CurlRest::new(token());
    assert_eq!(rest.clock_offset(), None);
    rest.record(1_800_000_100, 1_800_000_000);
    assert_eq!(
        rest.clock_offset(),
        Some(100),
        "Discord 100 s ahead, however long ago that answer came"
    );
}

#[test]
fn a_put_without_a_body_still_says_its_length() {
    let put = config(
        API,
        &token(),
        "PUT",
        "/channels/4001/thread-members/222",
        None,
        None,
    );
    assert!(
        put.contains("data-binary = \"\""),
        "no Content-Length gets a 411: {put}"
    );
    let get = config(API, &token(), "GET", "/channels/4001/messages", None, None);
    assert!(!get.contains("data-binary"), "a GET sends no body");
}

#[test]
fn only_an_unknown_server_means_the_bot_was_removed() {
    let e = |status: u16, body: &str| classify(status, body, "View Channel");
    assert_eq!(
        e(404, &json!({"code": 10004}).to_string()),
        RemoteError::Kicked
    );
    assert!(
        matches!(
            e(403, "<html>blocked</html>"),
            RemoteError::Api { code: 403, .. }
        ),
        "a 403 from the edge isn't a removal (Kicked forgets the pairing)"
    );
    assert!(matches!(
        e(403, &json!({"code": 20001}).to_string()),
        RemoteError::Api { code: 403, .. }
    ));
}
