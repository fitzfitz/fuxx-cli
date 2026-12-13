use super::*;

fn check(rows: &[(&str, Option<&str>)]) {
    for (line, want) in rows {
        assert_eq!(short_form(line).as_deref(), *want, "line: {line:?}");
    }
}

#[test]
fn the_specs_table() {
    check(&[
        ("pnpm dev", Some("pnpm dev")),
        ("cargo test --release -- --nocapture", Some("cargo test")),
        (
            "API_KEY=sk-123 npm run deploy --token abc",
            Some("npm run deploy"),
        ),
        ("sudo -E ./scripts/build.sh prod", Some("build.sh")),
        ("cargo build && cargo test", Some("cargo build …")),
        (
            "curl -H \"Authorization: Bearer x\" https://…",
            Some("curl"),
        ),
        ("$(which node) server.js", None),
    ]);
}

#[test]
fn the_on_screen_checks_commands() {
    check(&[
        ("sleep 5", Some("sleep")),
        ("sleep 8; true", Some("sleep …")),
        ("sh -c 'sleep 4; exit 3'", Some("sh")),
        ("FOO=secret sleep 6 --x", Some("sleep")),
        ("npm run build", Some("npm run build")),
        ("vim", Some("vim")),
        ("claude", Some("claude")),
    ]);
}

#[test]
fn wrappers_and_their_options_are_skipped() {
    check(&[
        ("env -i PATH=/bin make test", Some("make test")),
        ("time cargo build", Some("cargo build")),
        ("nohup ./run.sh &", Some("run.sh")),
        ("command git status", Some("git status")),
        ("exec zsh", Some("zsh")),
        ("sudo -i", Some("sudo")),
        ("sudo env FOO=1 nohup make", Some("make")),
        ("timeout 600 cargo test", Some("cargo test")),
    ]);
}

#[test]
fn run_exec_x_and_dlx_take_one_more_word() {
    check(&[
        ("pnpm dlx cowsay hi", Some("pnpm dlx cowsay")),
        ("bun x tsc --noEmit", Some("bun x tsc")),
        ("docker exec -it web sh", Some("docker exec")),
        ("npm run", Some("npm run")),
    ]);
}

#[test]
fn only_a_plain_word_follows_the_program() {
    let long = format!("git {}", "a".repeat(25));
    check(&[
        ("export TOKEN=abc", Some("export")),
        ("mysql -psecret", Some("mysql")),
        ("echo \"a && b\"", Some("echo")),
        (&long, Some("git")),
        ("git é", Some("git")),
    ]);
}

#[test]
fn another_command_adds_an_ellipsis() {
    check(&[
        ("make;ls", Some("make …")),
        ("a|b", Some("a …")),
        ("ls 2>&1 | less", Some("ls …")),
        ("make\nls", Some("make …")),
        ("cargo build &&", Some("cargo build")),
        ("sleep 5 &", Some("sleep")),
    ]);
}

#[test]
fn only_programs_that_take_subcommands_keep_a_second_word() {
    check(&[
        ("echo sk-live-123", Some("echo")),
        ("printf hunter2", Some("printf")),
        ("mytool s3cret", Some("mytool")),
        ("./deploy.sh prod", Some("deploy.sh")),
        ("ssh admin.example", Some("ssh")),
        ("git push", Some("git push")),
        ("yarn build", Some("yarn build")),
        ("go test", Some("go test")),
        ("docker compose", Some("docker compose")),
        ("kubectl apply", Some("kubectl apply")),
        ("just lint", Some("just lint")),
    ]);
}

#[test]
fn a_leading_cd_is_skipped() {
    check(&[
        ("cd web && pnpm dev", Some("pnpm dev")),
        ("cd web; pnpm dev", Some("pnpm dev")),
        ("cd \"my app\" && cargo test", Some("cargo test")),
        ("cd a && cd b && make test && make", Some("make test …")),
        ("cd web", Some("cd")),
        ("cd web &&", Some("cd")),
        ("cd web | less", Some("cd …")),
    ]);
}

#[test]
fn lines_that_cannot_be_read_have_none() {
    check(&[
        ("", None),
        ("   ", None),
        ("(cd src; make)", None),
        ("`which node` x", None),
        ("$EDITOR notes", None),
        ("echo \"unclosed", None),
        ("FOO=1", None),
    ]);
}

#[test]
fn control_characters_and_long_names_are_cut() {
    let long = "a".repeat(40);
    assert_eq!(short_form(&long), Some("a".repeat(PROGRAM_CAP)));
    assert_eq!(
        short_form("ma\u{7}ke\u{1b} test").as_deref(),
        Some("make test")
    );
    for line in [&long[..], "ma\u{7}ke\u{1b}[31m x"] {
        let got = short_form(line).unwrap();
        assert!(!got.chars().any(|c| c.is_control()), "{got:?}");
    }
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn the_banner_tables_bodies() {
    let rows = [
        (Some(0), 192, "Done in 3m 12s"),
        (Some(130), 3840, "Stopped after 1h 4m"),
        (Some(101), 40, "Failed (exit 101) after 40s"),
        (None, 120, "Finished after 2m"),
        (Some(-1), 5, "Failed (exit -1) after 5s"),
        (Some(256), 5, "Failed (exit 256) after 5s"),
    ];
    for (exit, s, want) in rows {
        assert_eq!(ending_words(Ending::of(exit), secs(s)), want);
    }
}

#[test]
fn endings_from_the_exit_code() {
    assert_eq!(Ending::of(Some(0)), Ending::Done);
    assert_eq!(Ending::of(Some(130)), Ending::Stopped);
    assert!(!Ending::Stopped.failed());
    assert!(!Ending::Done.failed());
    assert!(!Ending::Finished.failed());
    for n in [1, 101, 143, 255, 256, -1] {
        assert_eq!(Ending::of(Some(n)), Ending::Failed(n));
        assert!(Ending::of(Some(n)).failed());
    }
    assert_eq!(Ending::of(None), Ending::Finished);
}

#[test]
fn durations_use_two_units() {
    let rows = [
        (0, "0s"),
        (8, "8s"),
        (59, "59s"),
        (60, "1m"),
        (192, "3m 12s"),
        (3600, "1h"),
        (3661, "1h 1m"),
        (3840, "1h 4m"),
        (86_400, "1d"),
        (93_600, "1d 2h"),
        (90_300, "1d 1h"),
        (691_200, "8d"),
    ];
    for (s, want) in rows {
        assert_eq!(ran_label(secs(s)), want, "{s} s");
    }
}

#[test]
fn a_finished_command_in_the_list_and_in_activity() {
    let f = Finished {
        short: Some("pnpm build".to_string()),
        ending: Ending::Failed(101),
        ran: secs(40),
    };
    assert_eq!(f.listed(), "pnpm build · Failed (exit 101) after 40s");
    assert_eq!(f.logged(), "pnpm build — Failed (exit 101) after 40s");
    let none = Finished {
        short: None,
        ending: Ending::Done,
        ran: secs(3),
    };
    assert_eq!(none.name(), "command");
    assert_eq!(none.listed(), "command · Done in 3s");
}

fn started(short: &str) -> CommandMark {
    CommandMark::Started {
        short: Some(short.to_string()),
    }
}

#[test]
fn a_command_runs_from_its_start_to_its_end() {
    let mut run = CommandRun::default();
    let t0 = Instant::now();
    assert_eq!(
        run.on_mark(started("pnpm dev"), t0),
        Some(Change::Started(Some("pnpm dev".to_string())))
    );
    assert_eq!(run.running(), Some("pnpm dev"));
    let end = CommandMark::Ended { exit: Some(0) };
    assert_eq!(
        run.on_mark(end, t0 + Duration::from_secs(192)),
        Some(Change::Ended(Finished {
            short: Some("pnpm dev".to_string()),
            ending: Ending::Done,
            ran: Duration::from_secs(192),
        }))
    );
    assert_eq!(run.running(), None);
}

#[test]
fn an_end_with_no_start_is_nothing() {
    let mut run = CommandRun::default();
    let end = CommandMark::Ended { exit: Some(0) };
    assert_eq!(run.on_mark(end, Instant::now()), None);
    assert_eq!(run.running(), None);
}

#[test]
fn a_prompt_ends_the_name_without_a_result() {
    let mut run = CommandRun::default();
    let t0 = Instant::now();
    run.on_mark(started("pnpm dev"), t0);
    assert_eq!(run.on_mark(CommandMark::Prompt, t0), Some(Change::Cleared));
    assert_eq!(run.running(), None);
    assert_eq!(run.on_mark(CommandMark::Prompt, t0), None);
}

#[test]
fn unknown_forgets_the_running_command() {
    let mut run = CommandRun::default();
    let t0 = Instant::now();
    run.on_mark(started("pnpm dev"), t0);
    assert_eq!(run.on_mark(CommandMark::Unknown, t0), Some(Change::Cleared));
    assert_eq!(run.running(), None);
    assert_eq!(run.on_mark(CommandMark::Unknown, t0), None);
    let end = CommandMark::Ended { exit: Some(0) };
    assert_eq!(run.on_mark(end, t0), None);
}

#[test]
fn a_second_start_replaces_the_first() {
    let mut run = CommandRun::default();
    let t0 = Instant::now();
    run.on_mark(started("pnpm dev"), t0);
    let t1 = t0 + Duration::from_secs(5);
    assert_eq!(
        run.on_mark(started("cargo test"), t1),
        Some(Change::Started(Some("cargo test".to_string())))
    );
    assert_eq!(run.running(), Some("cargo test"));
    let end = CommandMark::Ended { exit: Some(1) };
    assert_eq!(
        run.on_mark(end, t1 + Duration::from_secs(2)),
        Some(Change::Ended(Finished {
            short: Some("cargo test".to_string()),
            ending: Ending::Failed(1),
            ran: Duration::from_secs(2),
        }))
    );
}

#[test]
fn a_command_with_no_short_form_still_ends() {
    let mut run = CommandRun::default();
    let t0 = Instant::now();
    assert_eq!(
        run.on_mark(CommandMark::Started { short: None }, t0),
        Some(Change::Started(None))
    );
    assert_eq!(run.running(), None);
    let end = CommandMark::Ended { exit: Some(0) };
    let Some(Change::Ended(done)) = run.on_mark(end, t0 + Duration::from_secs(3)) else {
        panic!("a command with no short form still ends");
    };
    assert_eq!(done.short, None);
    assert_eq!(done.name(), "command");
    assert_eq!(done.listed(), "command · Done in 3s");
}

/// M11ab: a card's duration, short (sub-second, then tenths, then M11q's two units).
#[test]
fn card_durations_read_short() {
    assert_eq!(card_duration(40), "0.04s");
    assert_eq!(card_duration(3_200), "3.2s");
    assert_eq!(card_duration(59_900), "59.9s");
    assert_eq!(card_duration(192_000), "3m 12s");
}
