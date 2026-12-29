use std::collections::HashSet;
use std::path::Path;

use fuxx_browser_ui::history::Visit;

use super::*;
use crate::agent_sessions::Entry;

const APP: &str = "/Users/me/code/my-app";

fn chat(id: &str, project: &str, title: Option<&str>, seen: u64) -> Entry {
    Entry {
        agent: "claude".into(),
        home: "/Users/me/.claude".into(),
        env: Vec::new(),
        id: id.into(),
        project: project.into(),
        title: title.map(Into::into),
        started: 1,
        seen,
        from_setup: false,
    }
}

fn visit(url: &str, title: &str, last_visit: u64) -> Visit {
    Visit {
        url: url.into(),
        title: title.into(),
        last_visit,
        visits: 1,
    }
}

fn set(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// The titles of what is offered in `APP`, in order.
fn titles(sessions: &[Entry], visits: &[Visit]) -> Vec<String> {
    offered(Some(APP), sessions, visits, &[], &[], &[])
}

fn offered(
    project: Option<&str>,
    sessions: &[Entry],
    visits: &[Visit],
    open: &[&str],
    deleting: &[&str],
    open_urls: &[&str],
) -> Vec<String> {
    let open_urls: Vec<String> = open_urls.iter().map(|u| u.to_string()).collect();
    let known = Known {
        sessions,
        open: &set(open),
        deleting: &set(deleting),
        visits,
        open_urls: &open_urls,
    };
    let things = last_things(project.map(Path::new), &known);
    things.iter().map(|t| t.title().to_string()).collect()
}

#[test]
fn two_chats_and_a_page() {
    let chats = [
        chat("a", APP, Some("one"), 10),
        chat("b", APP, Some("two"), 30),
        chat("c", APP, Some("three"), 20),
    ];
    let pages = [
        visit("https://a.dev", "old", 1),
        visit("https://b.dev", "new", 5),
    ];
    assert_eq!(titles(&chats, &pages), ["two", "three", "new"]);
    assert_eq!(titles(&chats[..1], &pages), ["one", "new"], "one page only");
}

#[test]
fn three_chats_without_a_page() {
    let chats: Vec<Entry> = (1..=5)
        .map(|n| chat(&n.to_string(), APP, Some(&format!("chat {n}")), n))
        .collect();
    assert_eq!(titles(&chats, &[]), ["chat 5", "chat 4", "chat 3"]);
}

#[test]
fn newest_first_whatever_its_kind() {
    let chats = [
        chat("a", APP, Some("one"), 10),
        chat("b", APP, Some("two"), 30),
    ];
    let pages = [visit("https://a.dev", "page", 20)];
    assert_eq!(titles(&chats, &pages), ["two", "page", "one"]);
}

#[test]
fn only_this_project() {
    let chats = [
        chat("a", APP, Some("here"), 10),
        chat("b", "/Users/me/code/api", Some("elsewhere"), 30),
    ];
    assert_eq!(titles(&chats, &[]), ["here"]);
    let none: [String; 0] = [];
    assert_eq!(
        offered(None, &chats, &[], &[], &[], &[]),
        none,
        "no project, no chats"
    );
}

#[test]
fn left_out() {
    let chats = [
        chat("open", APP, Some("open"), 60),
        chat("going", APP, Some("being deleted"), 50),
        chat("untitled", APP, None, 40),
        chat("blank", APP, Some("  "), 30),
        chat("ok", APP, Some("ok"), 20),
    ];
    let pages = [
        visit("https://a.dev", "shown", 9),
        visit("https://b.dev", "not shown", 8),
    ];
    let got = offered(
        Some(APP),
        &chats,
        &pages,
        &["open"],
        &["going"],
        &["https://a.dev"],
    );
    assert_eq!(got, ["ok", "not shown"]);
}

#[test]
fn no_page_while_history_is_off() {
    assert_eq!(titles(&[chat("a", APP, Some("one"), 1)], &[]), ["one"]);
    let untitled = [visit("https://a.dev/x", " ", 1)];
    assert_eq!(titles(&[], &untitled), ["https://a.dev/x"], "its address");
}

#[test]
fn going_on_with_one() {
    let known = Known {
        sessions: &[chat("a", APP, Some("one"), 10)],
        open: &set(&[]),
        deleting: &set(&[]),
        visits: &[visit("https://a.dev", "page", 5)],
        open_urls: &[],
    };
    let picks: Vec<Choice> = last_things(Some(Path::new(APP)), &known)
        .iter()
        .map(LastThing::choice)
        .collect();
    let resume = Choice::Resume {
        agent: "claude".into(),
        cwd: APP.into(),
        id: "a".into(),
    };
    assert_eq!(picks, [resume, Choice::Url("https://a.dev".into())]);
}

#[test]
fn ages() {
    const MIN: u64 = 60;
    const HOUR: u64 = 60 * MIN;
    const EAST: i64 = 7 * 3600;
    // Local midnight of 2026-12-29, seven hours east.
    let midnight = 20_816 * 24 * HOUR - 7 * HOUR;
    let day = 24 * HOUR;
    let noon = midnight + 12 * HOUR;
    let at = |seen, now| when(seen, now, EAST);
    assert_eq!(at(noon - 30, noon), "Just now");
    assert_eq!(at(noon + 90, noon), "Just now", "a clock set back");
    assert_eq!(at(noon - 12 * MIN, noon), "12m ago");
    assert_eq!(at(noon - 2 * HOUR, noon), "2h ago");
    assert_eq!(at(midnight - 10 * MIN, midnight + 10 * MIN), "20m ago");
    assert_eq!(at(noon - day, noon), "Yesterday");
    assert_eq!(at(noon - 24 * day, noon), "Dec 5");
    assert_eq!(at(noon - 389 * day, noon), "Dec 5, 2025");
}
