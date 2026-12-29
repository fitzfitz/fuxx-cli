use super::*;
use crate::agent_activity::{CheckWhat, How, ToolKind, Touch};

fn touch(p: &str, how: How) -> Touch {
    Touch {
        path: p.into(),
        how,
    }
}
const CHANGED: How = How::Changed {
    plus: None,
    minus: None,
    at: None,
};

#[test]
fn a_heredoc_body_is_not_read_as_commands() {
    let r = read_command(
        "python3 - <<'EOF'\nimport os\nos.remove('x.txt')\nEOF\ncargo test --bin fuxx cli:: 2>&1 | tail -20",
    );
    assert_eq!(
        r.check,
        Some((CheckWhat::Tests, "cargo test --bin fuxx cli::".into()))
    );
    assert!(!r.exit_trusted);
    assert_eq!(r.kind, ToolKind::Execute);
    assert!(
        r.touches
            .iter()
            .all(|t| !matches!(t.how, How::Changed { .. }))
    );
}

#[test]
fn a_heredoc_that_only_reads_touches_by_script_never_changes() {
    let r = read_command(
        "python3 - <<'EOF'\nsrc = open('src/api_client.rs').read()\nprint(src[:400])\nEOF",
    );
    assert_eq!(
        r.touches,
        vec![touch("src/api_client.rs", How::ScriptTouched)]
    );
    assert_eq!(r.kind, ToolKind::Execute);
    assert_eq!(r.derived, "Ran a script on api_client.rs");
}

#[test]
fn a_cat_heredoc_writes_its_target_and_its_body_names_nothing() {
    let r = read_command("cat > notes.txt <<'EOF'\nsee src/api.rs\nEOF");
    assert_eq!(r.touches, vec![touch("notes.txt", CHANGED)]);
    assert_eq!(r.kind, ToolKind::Edit);
}

#[test]
fn verbs_map_to_reads_searches_changes_and_checks() {
    for (cmd, kind, touches) in [
        (
            "sed -n '80,400p' src/api_client.rs",
            ToolKind::Read,
            vec![touch(
                "src/api_client.rs",
                How::Read {
                    lines: Some((80, 400)),
                },
            )],
        ),
        (
            "cat src/cli.rs | head -40",
            ToolKind::Read,
            vec![touch("src/cli.rs", How::Read { lines: None })],
        ),
        (
            "rg -n METHODS src/help_commands.rs",
            ToolKind::Search,
            vec![touch(
                "src/help_commands.rs",
                How::Searched { matches: None },
            )],
        ),
        (
            "sed -i '543s/old/new/' src/api.rs",
            ToolKind::Edit,
            vec![touch(
                "src/api.rs",
                How::Changed {
                    plus: None,
                    minus: None,
                    at: Some(543),
                },
            )],
        ),
        (
            "echo done > out.txt 2>/dev/null",
            ToolKind::Edit,
            vec![touch("out.txt", CHANGED)],
        ),
        (
            "rm src/old.rs",
            ToolKind::Delete,
            vec![touch("src/old.rs", CHANGED)],
        ),
        (
            "mv src/a.rs src/b.rs",
            ToolKind::Move,
            vec![touch("src/a.rs", CHANGED), touch("src/b.rs", CHANGED)],
        ),
    ] {
        let r = read_command(cmd);
        assert_eq!((r.kind, r.touches), (kind, touches), "{cmd}");
    }
    for (cmd, what, scope) in [
        (
            "cargo build 2>&1 | tail -5",
            CheckWhat::Build,
            "cargo build",
        ),
        (
            "cargo clippy --all-targets -- -D warnings",
            CheckWhat::Lint,
            "cargo clippy --all-targets -- -D warnings",
        ),
        ("cargo fmt --check", CheckWhat::Lint, "cargo fmt --check"),
        (
            "pytest tests/test_api.py -q",
            CheckWhat::Tests,
            "pytest tests/test_api.py",
        ),
        ("npx jest api", CheckWhat::Tests, "jest api"),
        ("npx vitest run api", CheckWhat::Tests, "vitest run api"),
        ("go test ./api/...", CheckWhat::Tests, "go test ./api/..."),
    ] {
        assert_eq!(
            read_command(cmd).check,
            Some((what, scope.to_string())),
            "{cmd}"
        );
    }
}

#[test]
fn scope_drops_output_flags_and_keeps_runner_target_and_filter() {
    let w = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    assert_eq!(
        scope_of(&w("cargo test -q --bin fuxx cli:: -- --nocapture")),
        "cargo test --bin fuxx cli::"
    );
    assert_eq!(
        scope_of(&w("RUST_LOG=debug cargo test --bin fuxx cli::")),
        "cargo test --bin fuxx cli::"
    );
    assert_ne!(
        scope_of(&w("cargo test --bin fuxx cli::")),
        scope_of(&w("cargo test --bin fuxx api::"))
    );
}

#[test]
fn a_checks_exit_is_trusted_only_when_nothing_after_it_can_replace_it() {
    for (cmd, trusted) in [
        ("cargo test", true),
        ("cargo test && echo ok", true),
        ("cd crates/a && cargo test", true),
        ("cargo fmt --check; echo done", false),
        ("cargo test || true", false),
        ("cargo test\necho done", false),
        ("cargo test 2>&1 | tail -20", false),
        ("cargo test &", false),
    ] {
        assert_eq!(read_command(cmd).exit_trusted, trusted, "{cmd}");
    }
}

#[test]
fn words_after_a_bare_dashdash_stay_in_the_scope_but_output_flags() {
    let w = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    for (wide, narrow) in [
        ("cargo test", "cargo test -- cli::"),
        ("cargo test", "cargo test -- --skip api"),
        ("cargo test", "cargo test -- --ignored"),
        ("cargo test", "cargo test -- --exact"),
        (
            "cargo clippy --all-targets -- -D warnings",
            "cargo clippy --all-targets",
        ),
    ] {
        assert_ne!(scope_of(&w(wide)), scope_of(&w(narrow)), "{narrow}");
    }
    assert_eq!(
        scope_of(&w(
            "cargo test cli:: -- --nocapture --show-output --color=always -q --test-threads=1 --format pretty"
        )),
        "cargo test cli::"
    );
    assert_eq!(
        scope_of(&w("cargo test -- --test-threads 2 --color never")),
        "cargo test"
    );
    assert_eq!(scope_filter("cargo test -- --skip api"), "");
    assert_eq!(scope_filter("cargo test -- cli::"), "cli::");
    assert_eq!(
        scope_filter("cargo clippy --all-targets -- -D warnings"),
        ""
    );
}

#[test]
fn several_checks_in_one_command_share_one_compound_scope() {
    assert_eq!(
        read_command("cargo clippy --all-targets -- -D warnings && cargo test").check,
        Some((
            CheckWhat::Lint,
            "cargo clippy --all-targets -- -D warnings && cargo test".into()
        ))
    );
    assert_eq!(
        read_command("cargo test -p a && cargo test -p b").check,
        Some((
            CheckWhat::Tests,
            "cargo test -p a && cargo test -p b".into()
        ))
    );
    assert_eq!(
        read_command("cargo clippy && cargo test").derived,
        "Ran lint + tests"
    );
}

#[test]
fn a_cd_scopes_the_check_and_prefixes_relative_paths() {
    let a = read_command("cd crates/a && cargo test");
    let b = read_command("cd crates/b && cargo test");
    assert_ne!(a.check, b.check);
    assert_eq!(
        a.check,
        Some((CheckWhat::Tests, "cd crates/a && cargo test".into()))
    );
    assert_eq!(
        read_command("cd crates/a && sed -i '3s/x/y/' src/lib.rs").touches,
        vec![touch(
            "crates/a/src/lib.rs",
            How::Changed {
                plus: None,
                minus: None,
                at: Some(3),
            },
        )]
    );
    assert_eq!(
        read_command("cd /tmp/fx/other && cat x.rs && cat /etc/hosts.txt").touches,
        vec![
            touch("/tmp/fx/other/x.rs", How::Read { lines: None }),
            touch("/etc/hosts.txt", How::Read { lines: None }),
        ]
    );
    assert_eq!(
        read_command("cd crates/a && cargo clippy && cargo test").check,
        Some((
            CheckWhat::Lint,
            "cd crates/a && cargo clippy && cargo test".into()
        ))
    );
}

#[test]
fn a_listing_says_the_command_it_ran() {
    assert_eq!(read_command("ls nope").derived, "Ran ls nope");
    assert_eq!(read_command("ls").derived, "Ran ls");
    assert_eq!(read_command("ls nope").kind, ToolKind::Search);
}

#[test]
fn timeout_wraps_a_check_and_its_seconds_are_skipped() {
    assert_eq!(
        read_command("timeout 600 cargo test --bin fuxx").check,
        Some((CheckWhat::Tests, "cargo test --bin fuxx".into()))
    );
}

#[test]
fn combined_sed_flags_with_i_edit_in_place() {
    for cmd in ["sed -Ei 's/a/b/' src/api.rs", "sed -ni '3p' src/api.rs"] {
        assert_eq!(read_command(cmd).kind, ToolKind::Edit, "{cmd}");
    }
    assert_eq!(read_command("sed -n '3p' src/api.rs").kind, ToolKind::Read);
}

#[test]
fn windows_line_endings_leave_no_carriage_return_in_words() {
    assert_eq!(
        read_command("cat src/api.rs\r\ncargo test\r\n").touches,
        vec![touch("src/api.rs", How::Read { lines: None })]
    );
    assert_eq!(
        read_command("cargo test\r").check,
        Some((CheckWhat::Tests, "cargo test".into()))
    );
}

#[test]
fn a_scripts_sed_patterns_and_plain_words_are_not_files() {
    let r = read_command(
        "python3 - <<'EOF'\nimport re, os.path\nsubprocess.run(['sed', '-i', 's/a/b/g', 'src/api.rs'])\nx = 'utf-8'\ny = 'os.path'\nEOF",
    );
    assert_eq!(r.touches, vec![touch("src/api.rs", How::ScriptTouched)]);
}

#[test]
fn an_unclosed_quote_or_garbage_reads_as_a_plain_run() {
    let r = read_command("echo 'unclosed");
    assert_eq!(r.kind, ToolKind::Execute);
    assert!(r.touches.is_empty() && r.check.is_none());
    for odd in ["", "<<", "| |", "python3 - <<EOF"] {
        let _ = read_command(odd);
    } // no panic
}

#[test]
fn paths_look_like_files_not_flags_numbers_or_urls() {
    for yes in ["src/api.rs", "notes.txt", "./src/cli.rs"] {
        assert!(looks_like_path(yes), "{yes}");
    }
    for no in [
        "--bin",
        "1.5",
        "https://example.com/a.js",
        "-n",
        "/dev/null",
    ] {
        assert!(!looks_like_path(no), "{no}");
    }
}

/// Where a command worked (the 2026-12-29 chore, a worktree in use by its agent's steps): the folders it went to, git's
/// `-C`, and a worktree it made; not a folder it only read.
#[test]
fn a_command_says_where_it_worked() {
    let places = |c: &str| read_command(c).places;
    for (command, at) in [
        ("cd /r/b && cargo test", vec!["/r/b"]),
        ("cd /r/b; git status | head", vec!["/r/b"]),
        ("(cd /r/b && make)", vec!["/r/b"]),
        ("cd /r && cd b && ls", vec!["/r", "/r/b"]),
        ("cd '/r/my app' && ls", vec!["/r/my app"]),
        ("git -C /r/b commit -m 'x y'", vec!["/r/b"]),
        ("cd /r && git -C b push", vec!["/r", "/r/b"]),
        ("git worktree add .worktrees/b", vec![".worktrees/b"]),
        ("git worktree add -b feat/b /r/b master", vec!["/r/b"]),
        (
            "git worktree add --lock --reason 'why not' /r/b",
            vec!["/r/b"],
        ),
        (
            "git -C /r worktree add -B b wt/b origin/b",
            vec!["/r", "/r/wt/b"],
        ),
        ("git worktree list", vec![]),
        ("git worktree remove /r/b", vec![]),
        ("cat /r/b/src/a.rs", vec![]),
        ("cd", vec![]),
        ("cd -", vec![]),
        ("cargo test", vec![]),
    ] {
        assert_eq!(places(command), at, "{command}");
    }
    let (activity, _) = crate::agent_activity::command_activity("cd /r/b && ls", None);
    assert_eq!(activity.places, ["/r/b"]);
}
