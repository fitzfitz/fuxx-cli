use super::host::{Here, Latest, here, latest, load, save};
use super::model::{Step, due, may_retry, next_step};
use super::*;
use fuxx_agent::providers::acp::updatable;
use fuxx_agent::updates::{Done, Owner, Updates};
use fuxx_base::version::Version;
use fuxx_plugins::fetch::{FetchError, Net};
use std::cell::RefCell;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

pub(super) const OLD: Version = Version(0, 174, 0);
pub(super) const NEW: Version = Version(0, 180, 0);

pub(super) fn updates(agent: &str) -> &'static Updates {
    let all = updatable();
    let found = all.iter().find(|(a, _)| *a == agent).expect(agent);
    found.1.updates().expect("its updates")
}

fn row(offer: Offer, doing: Doing) -> AgentRow {
    AgentRow {
        agent: "codex",
        updates: updates("codex"),
        now: Some(OLD),
        owner: Owner::Itself,
        offer,
        offline: false,
        doing,
        ended: None,
    }
}

fn newer() -> Offer {
    Offer::Newer {
        to: NEW,
        by_itself: true,
    }
}

#[test]
fn a_row_says_where_its_agent_stands() {
    let said = |offer, doing| {
        let row = row(offer, doing);
        (row.words(), row.button())
    };
    let nothing = |offer| said(offer, Doing::Nothing);
    let up = "0.174.0 \u{b7} Up to date";
    assert_eq!(nothing(Offer::UpToDate), (up.into(), None));
    assert_eq!(
        nothing(newer()),
        ("0.174.0 \u{2192} 0.180.0".into(), Some("Update"))
    );
    let own = "0.174.0 \u{b7} Updates itself";
    assert_eq!(
        nothing(Offer::UpdatesItself),
        (own.into(), Some("Update now"))
    );
    let major = "0.174.0 \u{2192} 0.180.0 \u{b7} A new major version: update it in a terminal";
    assert_eq!(nothing(Offer::Major(NEW)), (major.into(), None));
    let by_hand = "0.174.0 \u{2192} 0.180.0 \u{b7} Update it the way you installed it";
    assert_eq!(nothing(Offer::ByHand(NEW)), (by_hand.into(), None));

    let versions = "0.174.0 \u{2192} 0.180.0 \u{b7} ";
    for (doing, words) in [
        (Doing::Checking, "Checking\u{2026}"),
        (Doing::Waiting(1), "Waiting for 1 tab to finish"),
        (Doing::Waiting(2), "Waiting for 2 tabs to finish"),
        (Doing::Updating, "Updating\u{2026}"),
    ] {
        assert_eq!(said(newer(), doing), (format!("{versions}{words}"), None));
    }
    let ended = |offer, done| {
        let row = AgentRow {
            ended: Some(done),
            ..row(offer, Doing::Nothing)
        };
        (row.words(), row.button())
    };
    assert_eq!(
        ended(Offer::UpToDate, Done::Updated(NEW)),
        ("Updated to 0.180.0".into(), None)
    );
    let failed = format!("{versions}Couldn't update: no space left");
    assert_eq!(
        ended(newer(), Done::Failed("no space left".into())),
        (failed, Some("Update"))
    );
    let back = Done::PutBack {
        bad: NEW,
        back: OLD,
    };
    assert_eq!(
        ended(newer(), back).0,
        "0.180.0 didn't work with fuxx; back on 0.174.0"
    );
    // It is there: no arrow to it, and nothing to press.
    let stuck = "0.180.0 doesn't work with fuxx, and the version before couldn't be put back";
    assert_eq!(
        ended(Offer::UpToDate, Done::Stuck(NEW)),
        (stuck.into(), None)
    );
}

#[test]
fn a_row_without_a_version_offers_nothing() {
    let row = AgentRow {
        now: None,
        ..row(Offer::UpToDate, Doing::Nothing)
    };
    assert_eq!(row.words(), "Couldn't read its version");
    assert_eq!(row.button(), None);
}

#[test]
fn the_page_checks_at_most_once_in_ten_minutes() {
    let nine = Some(1_000);
    assert!(!due(Why::PageOpened, nine, 1_000 + 9 * 60));
    assert!(due(Why::PageOpened, nine, 1_000 + 10 * 60));
    assert!(due(Why::PageOpened, None, 1_000));
    assert!(due(Why::Asked, nine, 1_001) && due(Why::Schedule, nine, 1_001));
}

/// A registry that answers `Ok(version)`, or is out of reach; it keeps what it was asked.
struct Registry(Option<&'static str>, RefCell<Vec<String>>);

impl Net for Registry {
    fn get(&self, url: &str) -> Result<String, FetchError> {
        self.1.borrow_mut().push(url.into());
        let version = self.0.ok_or(FetchError::Offline)?;
        Ok(format!(r#"{{"version":"{version}"}}"#))
    }
    fn download(&self, _: &str, _: &Path) -> Result<(), FetchError> {
        Err(FetchError::Offline)
    }
}

fn registry(version: Option<&'static str>) -> Registry {
    Registry(version, RefCell::default())
}

/// `codex` as npm installs it under `name`: a script in the package, linked from `bin`. The PATH to find it on.
pub(super) fn npm_codex(name: &str) -> (PathBuf, String) {
    let prefix = fuxx_base::test_temp::dir(name);
    let package = prefix.join("lib/node_modules/@openai/codex/bin");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::create_dir_all(prefix.join("bin")).unwrap();
    let script = package.join("codex.js");
    std::fs::write(&script, "#!/bin/sh\necho codex-cli 0.174.0\n").unwrap();
    std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink(&script, prefix.join("bin/codex")).unwrap();
    let path = format!("{}:/usr/bin:/bin", prefix.join("bin").display());
    (prefix.canonicalize().unwrap(), path)
}

/// `codex` on `path` and the newest one `net` knows; none when it isn't installed.
pub(super) fn look(agent: &str, path: Option<&str>, net: &dyn Net) -> Option<(Here, Latest)> {
    let here = here(updates(agent), path)?;
    let latest = latest(here.updates, net);
    Some((here, latest))
}

#[test]
fn an_installed_agent_is_looked_at_where_it_is() {
    let (prefix, path) = npm_codex("updates-look");
    let net = registry(Some("0.180.0"));
    let (here, latest) = look("codex", Some(&path), &net).expect("installed");
    assert_eq!((here.now, latest), (Some(OLD), Ok(Some(NEW))));
    assert_eq!(here.owner, Owner::Npm { prefix });
    // Only the package's name leaves the Mac.
    let asked = ["https://registry.npmjs.org/@openai/codex/latest"];
    assert_eq!(*net.1.borrow(), asked);
    // Not installed: nothing is asked.
    let net = registry(Some("0.180.0"));
    assert!(look("opencode", Some(&path), &net).is_none());
    assert!(net.1.borrow().is_empty());
}

#[test]
fn a_folder_you_cant_write_to_is_updated_by_hand() {
    let (prefix, path) = npm_codex("updates-locked");
    let modules = prefix.join("lib/node_modules");
    std::fs::set_permissions(&modules, PermissionsExt::from_mode(0o555)).unwrap();
    let found = look("codex", Some(&path), &registry(Some("0.180.0")));
    std::fs::set_permissions(&modules, PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(found.expect("installed").0.owner, Owner::Elsewhere);
}

#[test]
fn offline_keeps_the_version_and_says_so() {
    let (_, path) = npm_codex("updates-offline");
    let mut known = AgentUpdates::default();
    known.found("codex", 0, look("codex", Some(&path), &registry(None)));
    let said: Vec<_> = known.rows().iter().map(AgentRow::words).collect();
    assert_eq!(said, ["0.174.0 \u{b7} Couldn't check for a newer version"]);
}

/// `agent` installed at `now`, npm having `latest`.
fn there(agent: &str, now: Version, latest: Latest) -> Option<(Here, Latest)> {
    let here = Here {
        updates: updates(agent),
        now: Some(now),
        owner: Owner::Itself,
    };
    Some((here, latest))
}

fn words(known: &mut AgentUpdates) -> String {
    known.row("codex").expect("its row").words()
}

#[test]
fn rows_keep_the_pages_order_and_an_update_its_words() {
    let mut known = AgentUpdates::default();
    for agent in ["agy", "opencode", "codex"] {
        known.found(agent, 0, there(agent, OLD, Ok(Some(NEW))));
    }
    let order: Vec<_> = known.rows().iter().map(|r| r.agent).collect();
    assert_eq!(order, ["codex", "opencode", "agy"]);
    // Uninstalled since: its row goes, but not while it is being updated (npm took its link away).
    known.found("opencode", 0, None);
    assert_eq!(known.rows().len(), 2);
    for doing in [Doing::Waiting(2), Doing::Updating] {
        known.row("codex").unwrap().doing = doing.clone();
        known.found("codex", 0, None);
        assert_eq!(known.row("codex").expect("its row").doing, doing);
    }
}

#[test]
fn a_version_is_shown_before_npm_answers() {
    let mut known = AgentUpdates::default();
    let (here, latest) = there("codex", OLD, Ok(Some(NEW))).unwrap();
    known.seen("codex", &here);
    assert_eq!(words(&mut known), "0.174.0 \u{b7} Checking\u{2026}");
    known.found("codex", 0, Some((here, latest)));
    assert_eq!(words(&mut known), "0.174.0 \u{2192} 0.180.0");
}

#[test]
fn an_update_that_waits_hears_what_changed_meanwhile() {
    let mut known = AgentUpdates {
        rows: vec![row(newer(), Doing::Waiting(1))],
        ..AgentUpdates::default()
    };
    let newest = Version(0, 181, 0);
    known.found("codex", 0, there("codex", NEW, Ok(Some(newest))));
    let row = known.row("codex").unwrap();
    assert_eq!(row.doing, Doing::Waiting(1));
    assert_eq!((row.now, row.newer()), (Some(NEW), Some(newest)));
    // Out of reach: it still knows where it goes.
    known.found("codex", 0, there("codex", NEW, Err(())));
    assert_eq!(known.row("codex").unwrap().newer(), Some(newest));
}

#[test]
fn a_look_begun_before_an_update_ended_says_nothing() {
    let mut known = updating(By::Itself);
    let began = known.looks_from("codex");
    known.found("codex", began, there("codex", OLD, Ok(Some(NEW))));
    known.ended("codex", Done::Updated(NEW), Some(NEW), 50);
    known.found("codex", began, there("codex", OLD, Ok(Some(NEW))));
    assert_eq!(words(&mut known), "Updated to 0.180.0");
    assert!(known.due_by_itself(60).is_empty());
}

#[test]
fn what_went_wrong_is_still_said_after_a_check_and_a_restart() {
    let look = || there("codex", OLD, Ok(Some(NEW)));
    let failed = "0.174.0 \u{2192} 0.180.0 \u{b7} Couldn't update: no space left";
    let bad = "0.180.0 didn't work with fuxx; back on 0.174.0";
    let back = Done::PutBack {
        bad: NEW,
        back: OLD,
    };
    for (done, said) in [(Done::Failed("no space left".into()), failed), (back, bad)] {
        let mut known = updating(By::Itself);
        known.ended("codex", done, Some(OLD), 50);
        known.found("codex", 1, look());
        assert_eq!(words(&mut known), said);
        let mut again = AgentUpdates {
            state: UpdatesState::from_json(&known.state.to_json()).unwrap(),
            ..AgentUpdates::default()
        };
        again.found("codex", 0, look());
        assert_eq!(words(&mut again), said);
        assert!(again.row("codex").unwrap().went_wrong());
        // A newer one may work.
        let newest = there("codex", OLD, Ok(Some(Version(0, 181, 0))));
        again.found("codex", 0, newest);
        assert_eq!(words(&mut again), "0.174.0 \u{2192} 0.181.0");
    }
    // Yours is kept while fuxx runs.
    let mut known = updating(By::You);
    known.ended("codex", Done::Failed("no space left".into()), Some(OLD), 50);
    known.found("codex", 1, look());
    assert_eq!(words(&mut known), failed);
}

#[test]
fn a_version_that_stays_and_doesnt_work_is_what_the_row_says() {
    let mut known = updating(By::You);
    known.ended("codex", Done::Stuck(NEW), Some(NEW), 50);
    let row = known.row("codex").unwrap();
    assert_eq!((row.now, row.newer()), (Some(NEW), None));
    known.found("codex", 1, there("codex", NEW, Ok(Some(NEW))));
    assert!(known.row("codex").unwrap().went_wrong());
}

#[test]
fn the_state_file_starts_anew_when_junk_and_is_left_alone_when_anothers() {
    let dir = fuxx_base::test_temp::dir("updates-state");
    let file = dir.join("agent-updates.json");
    assert_eq!(load(file.clone()).1, Some(file.clone()), "none yet");
    let state = UpdatesState {
        last_check: Some(7),
        ..UpdatesState::default()
    };
    save(&file, &state.to_json());
    assert_eq!(load(file.clone()), (state, Some(file.clone())));
    std::fs::write(&file, "junk").unwrap();
    let anew = (UpdatesState::default(), Some(file.clone()));
    assert_eq!(load(file.clone()), anew);
    std::fs::write(&file, r#"{"version":9}"#).unwrap();
    assert_eq!(load(file), (UpdatesState::default(), None));
}

#[test]
fn one_update_at_a_time_and_the_switch_only_stops_fuxxs_own() {
    assert_eq!(next_step(None, true, false), Step::Drop);
    for on in [true, false] {
        assert_eq!(next_step(Some(By::You), on, false), Step::Go);
        assert_eq!(next_step(Some(By::You), on, true), Step::Wait);
    }
    assert_eq!(next_step(Some(By::Itself), true, false), Step::Go);
    assert_eq!(next_step(Some(By::Itself), true, true), Step::Wait);
    assert_eq!(next_step(Some(By::Itself), false, false), Step::Drop);
    assert_eq!(next_step(Some(By::Itself), false, true), Step::Drop);
}

#[test]
fn a_failed_update_is_tried_again_after_a_day() {
    assert!(may_retry(None, 0));
    assert!(!may_retry(Some(1_000), 1_000 + 86_399));
    assert!(may_retry(Some(1_000), 1_000 + 86_400));
    // The clock went back: not yet.
    assert!(!may_retry(Some(1_000), 10));
}

/// `codex` with something newer, updated by `by`.
fn updating(by: By) -> AgentUpdates {
    AgentUpdates {
        rows: vec![row(newer(), Doing::Updating)],
        wanted: BTreeMap::from([("codex", by)]),
        ..AgentUpdates::default()
    }
}

#[test]
fn how_an_update_ended_decides_when_fuxx_tries_again() {
    let failed = || Done::Failed("no space left".into());
    let mut known = updating(By::Itself);
    assert_eq!(known.due_by_itself(50), ["codex"]);
    known.ended("codex", failed(), Some(OLD), 50);
    assert!(known.wanted.is_empty());
    assert_eq!(known.due_by_itself(60), [""; 0]);
    assert_eq!(known.due_by_itself(50 + 86_400), ["codex"]);

    // Your own try that failed says nothing about fuxx's.
    let mut known = updating(By::You);
    known.ended("codex", failed(), Some(OLD), 50);
    assert_eq!(known.due_by_itself(60), ["codex"]);

    // It works again: the failure is forgotten, and nothing newer is offered.
    known.wanted.insert("codex", By::Itself);
    known.ended("codex", failed(), Some(OLD), 50);
    assert_eq!(known.state.failed.len(), 1);
    known.ended("codex", Done::Updated(NEW), Some(NEW), 70);
    assert!(known.state.failed.is_empty());
    let row = known.row("codex").unwrap();
    assert_eq!((row.now, &row.offer), (Some(NEW), &Offer::UpToDate));

    // A version that didn't work isn't tried again.
    let mut known = updating(By::You);
    let back = Done::PutBack {
        bad: NEW,
        back: OLD,
    };
    known.ended("codex", back, Some(OLD), 50);
    assert_eq!(known.state.bad.get("codex"), Some(&NEW));
    assert_eq!(known.row("codex").unwrap().now, Some(OLD));
}

#[test]
fn what_updates_itself_or_only_by_hand_is_never_due() {
    let by_hand = Offer::Newer {
        to: NEW,
        by_itself: false,
    };
    for offer in [
        by_hand,
        Offer::UpToDate,
        Offer::UpdatesItself,
        Offer::Major(NEW),
        Offer::ByHand(NEW),
    ] {
        let known = AgentUpdates {
            rows: vec![row(offer, Doing::Nothing)],
            ..AgentUpdates::default()
        };
        assert_eq!(known.due_by_itself(50), [""; 0]);
    }
}

#[test]
fn a_version_that_changed_since_the_last_look_is_told_once() {
    let found = |now| there("agy", now, Ok(None));
    let mut known = AgentUpdates::default();
    assert_eq!(known.found("agy", 0, found(OLD)), None, "the first look");
    assert_eq!(known.found("agy", 0, found(OLD)), None);
    assert_eq!(known.found("agy", 0, found(NEW)), Some("agy"));
    assert_eq!(known.found("agy", 0, found(NEW)), None);
}

#[test]
fn an_update_goes_where_the_row_says_now_and_one_left_half_way_where_it_was_going() {
    let kept = |known: &mut AgentUpdates| {
        super::runner::job("codex", known).map(|(_, left, begun)| (left, begun.from, begun.to))
    };
    let mut known = updating(By::You);
    assert_eq!(kept(&mut known), Some((false, Some(OLD), Some(NEW))));
    // Nothing newer any more: you updated it while it waited.
    known.row("codex").unwrap().offer = Offer::UpToDate;
    assert_eq!(kept(&mut known), None);
    // fuxx closed in the middle of it: from and to as they were, whatever the row says.
    let begun = fuxx_agent::updates::Begun {
        from: Some(OLD),
        to: Some(NEW),
        owner: Owner::Itself,
    };
    known.state.begun.insert("codex".into(), begun);
    known.wanted.insert("codex", By::Begun);
    assert_eq!(kept(&mut known), Some((true, Some(OLD), Some(NEW))));
    known.ended("codex", Done::Updated(NEW), Some(NEW), 50);
    assert!(known.state.begun.is_empty(), "once");
}
