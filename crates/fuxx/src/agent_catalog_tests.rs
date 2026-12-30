use super::*;

/// A reading begun before the active account changed lands after it: dropped (the new account's is read).
#[test]
fn a_reading_from_before_a_switch_is_dropped() {
    let mut c = Catalogs::default();
    let now = Instant::now();
    assert!(c.begin_usage("claude", now));
    let old = c.usage_round("claude");
    c.forget_usage("claude");
    assert!(c.begin_usage("claude", now));
    let new = c.usage_round("claude");
    c.set_usage_of("claude", old, Lookup::Ready(Vec::new()), now);
    assert!(
        matches!(c.usage_last("claude"), Some(Lookup::Loading)),
        "the old account's is dropped"
    );
    c.set_usage_of("claude", new, Lookup::Failed("x".into()), now);
    assert!(matches!(c.usage_last("claude"), Some(Lookup::Failed(_))));
}
use fuxx_agent::providers::{AgentCommand, LimitState, UsageLimit};

fn sh(script: &str) -> Probe {
    Probe {
        argv: vec!["/bin/sh".into(), "-c".into(), script.into()],
        stdin: Vec::new(),
        until: None,
        env: Vec::new(),
    }
}

fn command(name: &str) -> AgentCommand {
    AgentCommand {
        name: name.into(),
        about: String::new(),
        kind: CommandKind::Command,
        aliases: Vec::new(),
    }
}

fn limit(name: &str, state: LimitState) -> RateLimit {
    RateLimit {
        limit: name.into(),
        state,
        resets_at: None,
        used_pct: None,
    }
}

#[test]
fn one_probe_per_agent_and_folder() {
    let mut c = Catalogs::default();
    let a = Path::new("/a");
    assert!(c.begin_catalog("claude", a));
    assert!(!c.begin_catalog("claude", a), "loading already");
    c.set_catalog("claude", a, Lookup::Ready(Catalog::default()));
    assert!(!c.begin_catalog("claude", a), "ready already");
    assert!(c.begin_catalog("claude", Path::new("/b")));
    assert!(c.begin_catalog("agy", a));
    c.set_catalog("agy", a, Lookup::Failed("no".into()));
    assert!(c.begin_catalog("agy", a), "a failure is tried again");
    assert_eq!(c.catalog("agy", a), Some(&Lookup::Loading));
}

#[test]
fn a_catalog_still_loading_fails_when_its_process_ends_unanswered() {
    let mut c = Catalogs::default();
    let a = Path::new("/a");
    // A tab closed (or its process ended) before the answer: the entry doesn't stay loading.
    assert!(c.begin_catalog("claude", a));
    assert!(c.fail_catalog_if_loading("claude", a, "it ended"));
    assert_eq!(
        c.catalog("claude", a),
        Some(&Lookup::Failed("it ended".into()))
    );
    assert!(
        c.begin_catalog("claude", a),
        "so the next asker tries again"
    );
    // A restart: the entry is still loading (begin says no), and the new process ending
    // unanswered fails it too.
    assert!(!c.begin_catalog("claude", a));
    assert!(c.fail_catalog_if_loading("claude", a, "again"));
    // An answer that came is not undone, and an agent never asked is not made up.
    c.set_catalog("claude", a, Lookup::Ready(Catalog::default()));
    assert!(!c.fail_catalog_if_loading("claude", a, "late"));
    assert!(matches!(c.catalog("claude", a), Some(Lookup::Ready(_))));
    assert!(!c.fail_catalog_if_loading("agy", a, "never asked"));
    assert!(c.catalog("agy", a).is_none());
}

#[test]
fn usage_is_kept_sixty_seconds() {
    let mut c = Catalogs::default();
    let t = Instant::now();
    assert!(c.usage("claude", t).is_none());
    assert!(c.begin_usage("claude", t));
    assert!(!c.begin_usage("claude", t), "loading already");
    c.set_usage("claude", Lookup::Ready(Vec::new()), t);
    assert!(c.usage("claude", t + Duration::from_secs(59)).is_some());
    assert!(!c.begin_usage("claude", t + Duration::from_secs(59)));
    assert!(c.usage("claude", t + Duration::from_secs(60)).is_none());
    assert!(c.begin_usage("claude", t + Duration::from_secs(60)));
}

#[test]
fn a_stale_usage_is_still_the_last_one_read() {
    let mut c = Catalogs::default();
    let t = Instant::now();
    assert!(c.usage_last("claude").is_none());
    c.set_usage("claude", Lookup::Ready(Vec::new()), t);
    assert!(c.usage("claude", t + Duration::from_secs(61)).is_none());
    assert_eq!(c.usage_last("claude"), Some(&Lookup::Ready(Vec::new())));
}

#[test]
fn a_rate_limit_replaces_its_own_limit_only() {
    let mut c = Catalogs::default();
    c.note_limit("claude", limit("Session", LimitState::Close));
    c.note_limit("claude", limit("Weekly", LimitState::Fine));
    c.note_limit("claude", limit("Session", LimitState::Reached));
    assert_eq!(
        c.limits("claude"),
        &[
            limit("Session", LimitState::Reached),
            limit("Weekly", LimitState::Fine)
        ]
    );
    assert!(c.limits("agy").is_empty());
}

#[test]
fn mark_skills_turns_those_commands_into_skills() {
    let mut c = Catalogs::default();
    let f = Path::new("/a");
    c.set_catalog(
        "claude",
        f,
        Lookup::Ready(Catalog {
            commands: vec![command("help"), command("review")],
            ..Catalog::default()
        }),
    );
    c.mark_skills("claude", f, &["review".to_string()]);
    let Some(Lookup::Ready(catalog)) = c.catalog("claude", f) else {
        panic!("ready");
    };
    assert_eq!(catalog.commands[0].kind, CommandKind::Command);
    assert_eq!(catalog.commands[1].kind, CommandKind::Skill);
}

#[test]
fn a_probe_reads_to_its_until_line() {
    fn is_b(line: &str) -> bool {
        line == "b"
    }
    let mut probe = sh("printf 'a\\nb\\nc\\n'");
    probe.until = Some(is_b);
    let out = run_probe(&probe, Path::new("/"), None, Duration::from_secs(5));
    assert_eq!(out, Ok("a\nb".to_string()));
    let all = run_probe(
        &sh("printf 'a\\nb\\n'"),
        Path::new("/"),
        None,
        Duration::from_secs(5),
    );
    assert_eq!(all, Ok("a\nb".to_string()));
}

#[test]
fn a_failing_probe_with_nothing_read_fails() {
    let out = run_probe(
        &sh("echo oops >&2; exit 3"),
        Path::new("/"),
        None,
        Duration::from_secs(5),
    );
    assert_eq!(out, Err("oops".to_string()));
}

#[test]
fn a_probe_past_its_deadline_is_killed_and_fails() {
    let pidfile = fuxx_base::test_temp::dir("fuxx-probe-pid");
    let probe = sh(&format!("echo $$ > {}; exec sleep 60", pidfile.display()));
    let started = Instant::now();
    let out = run_probe(&probe, Path::new("/"), None, Duration::from_millis(300));
    assert!(out.is_err(), "{out:?}");
    assert!(started.elapsed() < Duration::from_secs(3));
    let pid = std::fs::read_to_string(&pidfile).unwrap();
    let _ = std::fs::remove_file(&pidfile);
    let alive = std::process::Command::new("kill")
        .args(["-0", pid.trim()])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(!alive, "the probe's process is gone");
}

/// M11aq: a probe stopped (✦'s Esc) is killed at once and says so.
#[test]
fn a_stopped_probe_is_killed_and_says_so() {
    let stop = std::sync::atomic::AtomicBool::new(true);
    let started = Instant::now();
    let out = run_probe_stoppable(
        &sh("exec sleep 60"),
        Path::new("/"),
        None,
        Duration::from_secs(30),
        &stop,
    );
    assert_eq!(out, Err("stopped".to_string()));
    assert!(started.elapsed() < Duration::from_secs(3), "at once");
}

#[test]
fn a_missing_program_fails() {
    let probe = Probe {
        argv: vec!["fuxx-no-such-program".into()],
        stdin: Vec::new(),
        until: None,
        env: Vec::new(),
    };
    assert!(run_probe(&probe, Path::new("/"), None, Duration::from_secs(5)).is_err());
}

/// M11ap: Claude's live windows (from its stream while it works) over the last `/usage`
/// reading — a newer live value wins, an older one doesn't; with no reading yet, the live
/// windows alone.
#[test]
fn live_windows_freshen_the_last_reading() {
    let t0 = Instant::now();
    let read = |name: &str, left: u8| UsageLimit::Read {
        name: name.into(),
        left_pct: left,
        resets: None,
    };
    let reading = vec![UsageGroup {
        name: String::new(),
        about: None,
        limits: vec![
            read("Current session", 90),
            read("Current week (Fable)", 40),
        ],
    }];
    let live = |used: u8| RateLimit {
        limit: "Current session".into(),
        state: LimitState::Fine,
        resets_at: Some(1_800_000_000),
        used_pct: Some(used),
    };
    let mut c = Catalogs::default();
    assert_eq!(c.live_usage("claude"), None, "nothing read, nothing live");
    // Live only: its windows.
    c.note_limit_at("claude", live(30), t0);
    let only = c.live_usage("claude").expect("the live window");
    assert_eq!(
        only[0].limits,
        [UsageLimit::Read {
            name: "Current session".into(),
            left_pct: 70,
            resets: Some(1_800_000_000),
        }]
    );
    // A reading after it: the reading's numbers.
    c.set_usage(
        "claude",
        Lookup::Ready(reading.clone()),
        t0 + Duration::from_secs(5),
    );
    assert_eq!(
        c.live_usage("claude").expect("read")[0].limits,
        reading[0].limits
    );
    // A live value after the reading: it wins for its limit; the others stay.
    c.note_limit_at("claude", live(45), t0 + Duration::from_secs(9));
    let both = c.live_usage("claude").expect("both");
    assert_eq!(
        both[0].limits[0],
        UsageLimit::Read {
            name: "Current session".into(),
            left_pct: 55,
            resets: Some(1_800_000_000),
        }
    );
    assert_eq!(both[0].limits[1], read("Current week (Fable)", 40));
    // A background read under way (Loading): the last reading still shows, not nothing.
    assert!(c.begin_usage("claude", t0 + USAGE_REFRESH));
    let during = c.live_usage("claude").expect("kept while it reads again");
    assert!(
        during[0].limits.contains(&read("Current week (Fable)", 40)),
        "the reading's own limits too: {during:?}"
    );
}

/// A limit said without its number (only that it is fine) keeps the one known for the same period, and is no newer than
/// it was: a reading made since still wins.
#[test]
fn a_limit_said_without_its_number_keeps_the_one_known() {
    let t0 = Instant::now();
    let at = |secs: u64| t0 + Duration::from_secs(secs);
    let said = |used: Option<u8>, resets_at: i64| RateLimit {
        used_pct: used,
        resets_at: Some(resets_at),
        ..limit("Current session", LimitState::Fine)
    };
    let left = |c: &Catalogs| match &c.live_usage_at("claude", 0).expect("usage")[0].limits[0] {
        UsageLimit::Read { left_pct, .. } => *left_pct,
        other => panic!("{other:?}"),
    };
    let mut c = Catalogs::default();
    c.note_limit_at("claude", said(Some(30), 1_800), at(1));
    c.note_limit_at("claude", said(None, 1_800), at(2));
    assert_eq!(left(&c), 70);
    let reading = UsageGroup {
        name: String::new(),
        about: None,
        limits: vec![UsageLimit::Read {
            name: "Current session".into(),
            left_pct: 60,
            resets: Some(1_800),
        }],
    };
    c.set_usage("claude", Lookup::Ready(vec![reading]), at(3));
    c.note_limit_at("claude", said(None, 1_800), at(4));
    assert_eq!(left(&c), 60, "the reading is newer than the 30%");
    // Another period: the old number is not its.
    c.note_limit_at("claude", said(None, 9_000), at(5));
    assert_eq!(c.limits("claude")[0].used_pct, None);
}

/// M11ap: the background read comes every 5 minutes while the window is seen.
#[test]
fn usage_is_read_again_every_five_minutes_while_seen() {
    let t0 = Instant::now();
    assert!(refresh_due(None, t0, true), "never read");
    assert!(!refresh_due(Some(t0), t0 + Duration::from_secs(60), true));
    assert!(refresh_due(Some(t0), t0 + USAGE_REFRESH, true));
    assert!(
        !refresh_due(Some(t0), t0 + USAGE_REFRESH, false),
        "hidden: wait"
    );
}

/// The review's finding 4: no background reads while the status bar is off (or the window
/// unseen).
#[test]
fn reads_are_wanted_only_with_the_bar_shown_and_the_window_seen() {
    assert!(reads_wanted(true, true));
    assert!(!reads_wanted(true, false), "the status bar is off");
    assert!(!reads_wanted(false, true), "the window is hidden");
}

/// The review's finding 5: a limit whose reset has passed counts as unused, not as the
/// last number read; kept numbers after a failed read say so.
#[test]
fn a_passed_reset_counts_as_unused_and_old_numbers_say_so() {
    let mut c = Catalogs::default();
    let limit = |left, at| UsageLimit::Read {
        name: "Session".into(),
        left_pct: left,
        resets: Some(at),
    };
    let group = |l| UsageGroup {
        name: String::new(),
        about: None,
        limits: vec![l],
    };
    c.set_usage(
        "claude",
        Lookup::Ready(vec![group(limit(5, 1_000))]),
        Instant::now(),
    );
    let before = c.live_usage_at("claude", 900).expect("read");
    assert_eq!(before[0].limits[0], limit(5, 1_000), "not reset yet");
    let after = c.live_usage_at("claude", 1_001).expect("read");
    assert!(
        matches!(
            after[0].limits[0],
            UsageLimit::Read {
                left_pct: 100,
                resets: None,
                ..
            }
        ),
        "reset since: unused {after:?}"
    );
    assert_eq!(
        stale_note(true, Some(12 * 60)).as_deref(),
        Some("Couldn't refresh · updated 12m ago")
    );
    assert_eq!(
        stale_note(true, Some(10)).as_deref(),
        Some("Couldn't refresh · updated just now")
    );
    assert_eq!(stale_note(false, Some(600)), None, "it refreshed fine");
}

#[test]
fn models_read_again_replace_the_models_alone() {
    let model = |id: &str| fuxx_agent::providers::ModelChoice {
        id: id.into(),
        label: id.into(),
        resolves_to: None,
        efforts: Vec::new(),
    };
    let list = |models: &[&str], commands| Catalog {
        models: models.iter().map(|m| model(m)).collect(),
        commands,
        ..Catalog::default()
    };
    let mut c = Catalogs::default();
    let (read, waits) = (Path::new("/a"), Path::new("/b"));
    c.set_catalog(
        "codex",
        read,
        Lookup::Ready(list(&["old"], vec![command("review")])),
    );
    c.begin_catalog("codex", waits);
    let mut folders = c.folders("codex");
    folders.sort();
    assert_eq!(folders, [read, waits]);
    assert!(c.folders("agy").is_empty());
    let new = list(&["old", "new"], Vec::new());
    for folder in folders {
        c.set_models("codex", &folder, &new);
    }
    let kept = list(&["old", "new"], vec![command("review")]);
    assert_eq!(c.catalog("codex", read), Some(&Lookup::Ready(kept)));
    // A list on its way comes by itself.
    assert_eq!(c.catalog("codex", waits), Some(&Lookup::Loading));
}

#[test]
fn a_probe_never_replaces_what_a_tab_said_itself() {
    let (mut c, folder) = (Catalogs::default(), Path::new("/a"));
    let own = Catalog {
        fallback_models: true,
        ..Catalog::default()
    };
    assert!(c.begin_catalog("codex", folder));
    c.set_catalog("codex", folder, Lookup::Ready(own.clone()));
    c.probed("codex", folder, Ok(Catalog::default()));
    assert_eq!(c.catalog("codex", folder), Some(&Lookup::Ready(own)));
    // Nothing came meanwhile: its answer stands.
    let other = Path::new("/b");
    assert!(c.begin_catalog("codex", other));
    c.probed("codex", other, Err("no answer".into()));
    let failed = Lookup::Failed("no answer".into());
    assert_eq!(c.catalog("codex", other), Some(&failed));
}
