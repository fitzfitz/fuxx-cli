//! M11bj's recordings (Task 1): every fixture the one-door readings are built against is there,
//! is JSON lines, and is scrubbed (no home folder, no temp folder, no real email address — the
//! scrub's own `user@example.com` stands in for one).

use std::path::Path;

/// The recordings, relative to the workspace root.
const RECORDED: &[&str] = &[
    "crates/fuxx-agent/src/providers/fixtures/claude-tasks.jsonl",
    "crates/fuxx-agent/src/providers/fixtures/claude-tasks-subagent.jsonl",
    "crates/fuxx-agent/src/providers/fixtures/claude-background-moved.jsonl",
    "crates/fuxx-agent/src/providers/fixtures/claude-monitor.jsonl",
    "crates/fuxx-agent/src/providers/fixtures/agy-tasks.jsonl",
    "crates/fuxx-agent/src/providers/fixtures/agy-background-daemon-transcript.jsonl",
    "crates/fuxx-acp/tests/fixtures/acp-claude-tasks.jsonl",
    "crates/fuxx-acp/tests/fixtures/acp-claude-background-moved.jsonl",
    "crates/fuxx-acp/tests/fixtures/acp-gemini-tasks.jsonl",
    "crates/fuxx-acp/tests/fixtures/acp-opencode-tasks.jsonl",
    "crates/fuxx-acp/tests/fixtures/acp-agy-tasks.jsonl",
    "crates/fuxx-acp/tests/fixtures/acp-gemini-subagent.jsonl",
    "crates/fuxx-acp/tests/fixtures/acp-opencode-subagent.jsonl",
    "crates/fuxx-codex/tests/fixtures/codex-subagent.jsonl",
];

/// A real email address in `line`: an `@` with a letter after it and a `.` later in the same
/// word, other than the scrub's `@example.com`.
fn has_email(line: &str) -> bool {
    line.split(|c: char| c.is_whitespace() || c == '"')
        .any(|word| match word.split_once('@') {
            Some((user, domain)) => {
                !user.is_empty()
                    && domain.starts_with(|c: char| c.is_ascii_alphabetic())
                    && domain.contains('.')
                    && !domain.starts_with("example.com")
            }
            None => false,
        })
}

#[test]
fn fixtures_are_recorded_and_scrubbed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for rel in RECORDED {
        let text = std::fs::read_to_string(root.join(rel))
            .unwrap_or_else(|e| panic!("{rel} is not recorded: {e}"));
        assert!(text.lines().any(|l| !l.trim().is_empty()), "{rel} is empty");
        for (n, line) in text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
        {
            assert!(
                serde_json::from_str::<serde_json::Value>(line).is_ok(),
                "{rel}:{} is not JSON",
                n + 1
            );
            for leak in ["/Users/", "/private/var/"] {
                assert!(!line.contains(leak), "{rel}:{} has {leak}", n + 1);
            }
            assert!(!has_email(line), "{rel}:{} has an email address", n + 1);
        }
    }
}

#[test]
fn an_email_is_told_from_a_decorator() {
    assert!(has_email(r#"{"owner":"someone@mail.org"}"#));
    assert!(!has_email(r#"{"email":"user@example.com"}"#));
    assert!(!has_email("@tab:handle and x@1.2"));
    assert!(!has_email("npm i @types/node"));
}
