//! Requests followed from what Chrome said of them: the messages are Chrome 159's own, cut to what is read.

use serde_json::{Value, json};

use super::*;

const URL: &str = "http://a.test/api";

fn log(said: &[(&str, Value)]) -> Log {
    let mut log = Log::default();
    hears(&mut log, said);
    log
}

fn hears(log: &mut Log, said: &[(&str, Value)]) {
    for (method, params) in said {
        log.hears(&format!("Network.{method}"), params);
    }
}

fn asks(id: &str, kind: &str, at: f64) -> (&'static str, Value) {
    let request = json!({"url": URL, "method": "POST", "headers": {"Accept": "*/*"}});
    (
        "requestWillBeSent",
        json!({"requestId": id, "type": kind, "request": request, "wallTime": 1000.0 + at, "timestamp": at}),
    )
}

fn answers(id: &str, status: u16) -> (&'static str, Value) {
    let response =
        json!({"status": status, "mimeType": "application/json", "headers": {"X-A": "1"}});
    (
        "responseReceived",
        json!({"requestId": id, "response": response}),
    )
}

fn ends(id: &str, at: f64) -> (&'static str, Value) {
    ("loadingFinished", json!({"requestId": id, "timestamp": at}))
}

fn lines(log: &Log, after: u64) -> Vec<String> {
    log.requests(after)
        .1
        .iter()
        .map(|r| r.to_string())
        .collect()
}

#[test]
fn a_request_is_listed_with_its_number() {
    let log = log(&[
        asks("1", "Fetch", 1.0),
        asks("2", "Image", 1.0),
        asks("3", "XHR", 2.0),
        answers("1", 200),
        ends("1", 1.5),
        (
            "loadingFailed",
            json!({"requestId": "3", "timestamp": 2.1, "errorText": "net::ERR_CONNECTION_REFUSED"}),
        ),
        asks("4", "Document", 3.0),
    ]);
    assert_eq!(
        lines(&log, 0),
        [
            "1. POST http://a.test/api 200 (500 ms)",
            "2. POST http://a.test/api failed: connection refused (100 ms)",
            "3. POST http://a.test/api still going",
        ]
    );
}

#[test]
fn only_what_is_new_is_listed_and_one_that_ended_is_new() {
    let mut log = log(&[
        asks("1", "Fetch", 1.0),
        asks("2", "Fetch", 1.0),
        ends("1", 2.0),
    ]);
    let (last, all) = log.requests(0);
    assert_eq!(all.len(), 2);
    // As the page's recorder counts: the time, in milliseconds.
    assert!(last >= 1_001_000, "{last}");
    assert_eq!(log.requests(last), (last, vec![]));
    hears(&mut log, &[answers("2", 204), ends("2", 3.0)]);
    let (next, new) = log.requests(last);
    assert!(next > last);
    assert_eq!(
        new[0].to_string(),
        "2. POST http://a.test/api 204 (2000 ms)"
    );
    assert_eq!(new.len(), 1);
}

#[test]
fn the_newest_are_kept() {
    let mut log = Log::default();
    for n in 0..300 {
        hears(&mut log, &[asks(&n.to_string(), "Fetch", f64::from(n))]);
    }
    let kept = log.requests(0).1;
    assert_eq!(kept.len(), 200);
    assert_eq!((kept[0].n, kept[199].n), (Some(101), Some(300)));
    assert!(log.find(100).is_none() && log.find(101).is_some());
}

/// Chrome tells of each step under one id, and what the network really sent comes after the next step has begun.
#[test]
fn a_redirect_is_a_request_of_its_own() {
    let mut second = asks("1", "Document", 1.2);
    second.1["request"]["url"] = json!("http://a.test/two");
    second.1["redirectResponse"] = json!({"status": 302, "headers": {"location": "/two"}});
    let extra = |cookie: &str| {
        (
            "requestWillBeSentExtraInfo",
            json!({"requestId": "1", "headers": {"Cookie": cookie, ":authority": "a.test"}}),
        )
    };
    let more = |status: u16, set: &str| {
        (
            "responseReceivedExtraInfo",
            json!({"requestId": "1", "statusCode": status, "headers": {"set-cookie": set}}),
        )
    };
    let log = log(&[
        asks("1", "Document", 1.0),
        second,
        extra("first=1"),
        more(302, "a=1"),
        extra("second=1"),
        answers("1", 200),
        more(200, "b=1"),
        ends("1", 1.3),
    ]);
    assert_eq!(
        lines(&log, 0),
        [
            "1. POST http://a.test/api 302 (200 ms)",
            "2. POST http://a.test/two 200 (100 ms)",
        ]
    );
    let first = log.find(1).unwrap();
    assert_eq!(first.body_of(), None, "the id is the next step's");
    let told = first.exchange(None, Err("no".into()));
    let header = |part: &Part| part.headers[0].to_string();
    assert_eq!(header(&told.sent), "cookie: first=•••");
    assert_eq!(header(&told.got), "set-cookie: a=•••");
    let second = log.find(2).unwrap();
    assert_eq!(second.body_of(), Some("1"));
    assert_eq!(
        header(&second.exchange(None, Err("no".into())).sent),
        "cookie: second=•••"
    );
}

/// The network's word can come before the request's own.
#[test]
fn what_comes_early_waits_for_its_request() {
    let log = log(&[
        (
            "requestWillBeSentExtraInfo",
            json!({"requestId": "1", "headers": {"Cookie": "a=1"}}),
        ),
        asks("1", "Fetch", 1.0),
    ]);
    let told = log.find(1).unwrap().exchange(None, Err("no".into()));
    assert_eq!(told.sent.headers[0].to_string(), "cookie: a=•••");
}

fn posted() -> Log {
    let mut asked = asks("1", "Fetch", 1.0);
    asked.1["request"]["hasPostData"] = json!(true);
    asked.1["request"]["headers"] =
        json!({"Content-Type": "application/json", "Authorization": "Bearer abc"});
    log(&[asked, answers("1", 200), ends("1", 1.1)])
}

fn text(body: &str) -> Result<Value, String> {
    Ok(json!({"body": body, "base64Encoded": false}))
}

#[test]
fn a_request_in_full_keeps_its_secrets() {
    let log = posted();
    let told = log.find(1).unwrap().exchange(
        Some(r#"{"user":"ana","password":"hunter2"}"#.into()),
        text(r#"{"token":"abc","name":"Ana"}"#),
    );
    insta::assert_snapshot!(told.to_string(), @r#"
    1. POST http://a.test/api 200 (100 ms)

    sent:
    authorization: Bearer •••
    content-type: application/json

    {"user":"ana","password":"•••"}

    got:
    x-a: 1

    {"token":"•••","name":"Ana"}
    "#);
}

#[test]
fn a_body_is_cut_and_a_binary_one_is_only_named() {
    let log = posted();
    let got = |body| {
        let part = log.find(1).unwrap().exchange(None, body).got;
        (part.body.map(|b| b.len()), part.note)
    };
    let long = "é".repeat(30_000);
    assert_eq!(
        got(text(&long)),
        (
            Some(20_000 + "…".len()),
            Some("the first 20 KB of 60 KB".into())
        )
    );
    let bytes = json!({"body": "AAECAw==", "base64Encoded": true});
    assert_eq!(
        got(Ok(bytes)),
        (None, Some("application/json, 4 B: not text".into()))
    );
    assert_eq!(got(text("")), (None, None));
    assert_eq!(
        got(Err("No resource with given identifier found".into())),
        (None, Some("its body is no longer there".into()))
    );
}

#[test]
fn one_still_going_says_so_and_a_failed_one_has_no_body() {
    let going = log(&[asks("1", "Fetch", 1.0)]);
    let entry = going.find(1).unwrap();
    assert_eq!(entry.body_of(), None);
    let part = entry.exchange(None, Err("x".into())).got;
    assert_eq!(part.note.as_deref(), Some("no answer yet"));
    let failed = log(&[
        asks("1", "Fetch", 1.0),
        (
            "loadingFailed",
            json!({"requestId": "1", "timestamp": 2.0, "errorText": "net::ERR_ABORTED", "canceled": true}),
        ),
    ]);
    let entry = failed.find(1).unwrap();
    assert_eq!(entry.body_of(), None);
    assert_eq!(entry.exchange(None, Err("x".into())).got, Part::default());
}

/// Another Chrome: a number of the one before still names its request, whose body is gone with it.
#[test]
fn a_chrome_that_is_gone_takes_the_bodies() {
    let mut log = posted();
    log.chrome_goes();
    let entry = log.find(1).unwrap();
    assert_eq!(entry.body_of(), None);
    let part = entry.exchange(None, Err("x".into())).got;
    assert_eq!(part.note.as_deref(), Some("its body is no longer there"));
    hears(&mut log, &[asks("1", "Fetch", 9.0)]);
    assert_eq!(log.requests(0).1.len(), 2);
}

/// A script that only looks at the status never reads the rest, and Chrome then never says it ended.
#[test]
fn one_answered_and_not_read_says_its_status() {
    let mut log = log(&[asks("1", "Fetch", 1.0)]);
    let (seen, _) = log.requests(0);
    hears(&mut log, &[answers("1", 403)]);
    assert_eq!(
        lines(&log, seen),
        ["1. POST http://a.test/api 403, still coming"]
    );
    let part = log.find(1).unwrap().exchange(None, Err("x".into())).got;
    assert_eq!(part.note.as_deref(), Some("its body is still coming"));
}
