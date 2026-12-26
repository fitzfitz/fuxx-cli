//! Tests for the list of panels: which shows, and which works.

use gpui::{IntoElement, Render, TestAppContext, div};

use super::*;

/// The window's host: whether it is in a repo, and what its panels did.
#[derive(Default)]
struct Host {
    in_repo: bool,
    did: Vec<&'static str>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn drawn(_: &Host, _: PanelRoom, _: &mut Window, _: &mut Context<Host>) -> AnyElement {
    div().into_any_element()
}

/// Notes (always there), then git (only in a repo: it finds that out in `look`), then the log (no hooks).
fn list() -> PanelList<Host> {
    PanelList::new(vec![
        PanelKind::new("notes", "Notes", Icon::Folder, drawn)
            .looks(|h, _| h.did.push("notes looked"))
            .refreshes(|h, _| h.did.push("notes refreshed"))
            .goes_stale(|h| h.did.push("notes stale")),
        PanelKind::new("git", "Git", Icon::GitCompare, drawn)
            .shown_when(|h| h.in_repo)
            .looks(|h, _| {
                h.in_repo = true;
                h.did.push("git looked");
            })
            .refreshes(|h, _| h.did.push("git refreshed"))
            .goes_stale(|h| h.did.push("git stale")),
        PanelKind::new("log", "Log", Icon::Activity, drawn),
    ])
}

fn shown(host: &Host) -> Vec<&'static str> {
    list().shown(host).map(|p| p.key).collect()
}

#[test]
fn strip_order_is_registration_order() {
    let mut host = Host::default();
    assert_eq!(shown(&host), ["notes", "log"]);
    host.in_repo = true;
    assert_eq!(shown(&host), ["notes", "git", "log"]);
}

#[test]
fn a_panel_not_shown_gives_the_first() {
    let list = list();
    let mut host = Host::default();
    assert_eq!(list.chosen("git", &host).key, "notes");
    assert_eq!(list.chosen("log", &host).key, "log");
    // Still the chosen one: it shows again once it can.
    host.in_repo = true;
    assert_eq!(list.chosen("git", &host).key, "git");
    assert_eq!(list.get("git").map(|p| p.label), Some("Git"));
}

#[test]
fn an_unknown_key_gives_the_first() {
    let list = list();
    assert_eq!(list.known(Some("git")), "git", "known, shown or not");
    for unknown in [None, Some("bogus"), Some("Git"), Some("")] {
        assert_eq!(list.known(unknown), "notes", "{unknown:?}");
    }
    assert_eq!(list.chosen("bogus", &Host::default()).key, "notes");
    assert!(list.get("bogus").is_none());
}

#[test]
fn only_the_chosen_panel_refreshes_and_every_panel_looks() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host::default());
    let did = |cx: &mut TestAppContext, key: &str| {
        window
            .update(cx, |host, _, cx| {
                list().refresh(key, host, cx);
                std::mem::take(&mut host.did)
            })
            .unwrap()
    };
    assert_eq!(
        did(&mut cx, "notes"),
        ["notes looked", "git looked", "notes refreshed"]
    );
    // What a look finds counts for the refresh after it: git shows from now on.
    window.update(&mut cx, |h, _, _| h.in_repo = false).unwrap();
    assert_eq!(
        did(&mut cx, "git"),
        ["notes looked", "git looked", "git refreshed"]
    );
    // One without the hook: nothing, and nobody refreshes in its place.
    assert_eq!(did(&mut cx, "log"), ["notes looked", "git looked"]);
}

#[test]
fn a_stand_in_goes_stale_with_the_chosen_one() {
    let stale = |key: &str, in_repo| {
        let mut host = Host {
            in_repo,
            ..Host::default()
        };
        list().go_stale(key, &mut host);
        host.did
    };
    assert_eq!(stale("git", true), ["git stale"]);
    // Notes shows in its place: it is what the person sees brought up to date.
    assert_eq!(stale("git", false), ["git stale", "notes stale"]);
    assert_eq!(stale("notes", true), ["notes stale"], "once");
    assert!(stale("log", true).is_empty(), "one without the hook");
}

#[test]
fn a_panel_left_plain_shows_and_takes_no_keys() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host::default());
    window
        .update(&mut cx, |host, window, cx| {
            let list = list();
            let log = list.get("log").expect("registered");
            assert!((log.shown)(host) && !(log.has_keys)(host, window, cx));
            (log.stale)(host);
            (log.look)(host, cx);
            (log.refresh)(host, cx);
            (log.follow)(host, cx);
            (log.prepare)(host, true, window, cx);
            assert!(host.did.is_empty());
        })
        .unwrap();
}
