//! The shared curl runner: the token never in its arguments, config values escaped as curl reads them back, the
//! reply read from the end with its status and `Date` header.

use super::*;
use proptest::prelude::*;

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
fn the_arguments_hold_no_secret() {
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
fn the_date_header_is_read() {
    assert_eq!(
        http_date("Mon, 14 Dec 2026 10:00:00 GMT"),
        Some(1_797_242_400)
    );
    assert_eq!(http_date("Thu, 01 Jan 1970 00:00:10 GMT"), Some(10));
    assert_eq!(http_date("yesterday"), None);
}
