//! Agent tabs record the sessions they start: where each agent keeps them, and what counts as fuxx's.

use std::path::{Path, PathBuf};

use crate::agent_sessions::store::Record;
use crate::agent_sessions::{Began, record_started};
use fuxx_agent::providers::by_name;

const HOME: &str = "/Users/me";

fn home_of(provider: &str, env: &[(&str, &str)]) -> Option<PathBuf> {
    let env: Vec<(String, String)> = env
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    by_name(provider)
        .expect(provider)
        .session_home(&env, Path::new(HOME))
}

#[test]
fn session_home_follows_the_account() {
    for claude in ["claude", "claude+acp"] {
        assert_eq!(
            home_of(claude, &[]),
            Some(PathBuf::from("/Users/me/.claude"))
        );
        assert_eq!(
            home_of(claude, &[("CLAUDE_CONFIG_DIR", "/a/claude-work")]),
            Some(PathBuf::from("/a/claude-work"))
        );
    }
    assert_eq!(
        home_of("codex", &[]),
        Some(PathBuf::from("/Users/me/.codex"))
    );
    assert_eq!(
        home_of("codex", &[("CODEX_HOME", "/a/codex-work")]),
        Some(PathBuf::from("/a/codex-work"))
    );
    assert_eq!(
        home_of("gemini", &[]),
        Some(PathBuf::from("/Users/me/.gemini"))
    );
    assert_eq!(
        home_of("gemini", &[("GEMINI_CLI_HOME", "/a/gem")]),
        Some(PathBuf::from("/a/gem/.gemini"))
    );
    assert_eq!(
        home_of("opencode", &[]),
        Some(PathBuf::from("/Users/me/.local/share/opencode"))
    );
    assert_eq!(
        home_of("opencode", &[("XDG_DATA_HOME", "/a/oc/data")]),
        Some(PathBuf::from("/a/oc/data/opencode"))
    );
}

#[test]
fn agy_and_custom_have_no_home() {
    assert_eq!(home_of("agy", &[]), None);
    assert_eq!(home_of("agy+acp", &[]), None);
    use fuxx_acp::AcpProfile;
    let custom = fuxx_acp::profiles::generic::Generic::new(vec!["kimi".into(), "acp".into()]);
    assert_eq!(custom.session_home(&[], Path::new(HOME)), None);
}

fn start(record: &mut Record, id: &str, resumed: Option<&str>) {
    start_at(record, id, resumed, None, 1_800_000_000);
}

fn start_at(
    record: &mut Record,
    id: &str,
    resumed: Option<&str>,
    previous: Option<&str>,
    now: u64,
) {
    let began = Began {
        agent: "claude",
        home: PathBuf::from("/Users/me/.claude"),
        env: &[],
        id,
        project: Path::new("/w/my-app"),
        resumed,
        title: Some("A tab"),
        previous,
    };
    record_started(record, began, now);
}

fn from_setup(record: &Record, id: &str) -> bool {
    record
        .entries()
        .iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("{id} recorded"))
        .from_setup
}

#[test]
fn a_new_session_is_fuxxs() {
    let mut record = Record::default();
    start(&mut record, "a", None);
    assert!(!from_setup(&record, "a"));
    let e = &record.entries()[0];
    assert_eq!(e.project, Path::new("/w/my-app"));
    assert_eq!(e.title.as_deref(), Some("A tab"));
    assert_eq!((e.started, e.seen), (1_800_000_000, 1_800_000_000));
}

#[test]
fn a_resumed_unknown_session_is_from_your_setup() {
    let mut record = Record::default();
    start(&mut record, "x", Some("x"));
    assert!(from_setup(&record, "x"));
}

#[test]
fn a_resumed_known_session_stays_fuxxs() {
    let mut record = Record::default();
    start(&mut record, "a", None);
    start(&mut record, "a", Some("a"));
    assert!(!from_setup(&record, "a"));
    assert_eq!(record.entries().len(), 1);
}

#[test]
fn new_after_a_resumed_session_is_fuxxs() {
    let mut record = Record::default();
    // Resumed from Terminal (unknown), then `/new` in the tab: the run's resume is settled by then.
    start(&mut record, "x", Some("x"));
    start(&mut record, "y", None);
    assert!(from_setup(&record, "x"));
    assert!(!from_setup(&record, "y"));
}

#[test]
fn a_terminal_agentic_claude_tab_records() {
    // The stream-json Claude tab and the Native one keep sessions in the same folder: both record.
    let env = [("CLAUDE_CONFIG_DIR", "/a/b")];
    assert!(home_of("claude", &[]).is_some());
    assert_eq!(home_of("claude", &env), home_of("claude+acp", &env));
}

#[test]
fn a_fork_is_recorded() {
    let mut record = Record::default();
    start(&mut record, "x", Some("x"));
    // The fork's tab asked for `x` and the agent began `f`: a new id, fuxx's.
    start(&mut record, "f", Some("x"));
    assert!(from_setup(&record, "x"));
    assert!(!from_setup(&record, "f"));
}

#[test]
fn a_rewind_to_a_new_id_is_recorded() {
    let mut record = Record::default();
    start(&mut record, "a", None);
    start(&mut record, "r", None);
    let ids: Vec<&str> = record.entries().iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["a", "r"]);
    assert!(!from_setup(&record, "r"));
}

#[test]
fn moving_on_marks_the_old_session_used() {
    let mut record = Record::default();
    start_at(&mut record, "ses_a", None, None, 1_800_000_000);
    // `/new` an hour and a half later: the tab used "ses_a" until then.
    start_at(&mut record, "ses_b", None, Some("ses_a"), 1_800_005_400);
    let seen = |id: &str| record.entries().iter().find(|e| e.id == id).unwrap().seen;
    assert_eq!(seen("ses_a"), 1_800_005_400);
    assert_eq!(seen("ses_b"), 1_800_005_400);
}
