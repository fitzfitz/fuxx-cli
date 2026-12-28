use super::super::by_name;
use super::super::protocol::{Protocol, tab_provider};

/// As `ps` shows it under Codex 0.174 (2026-12-28).
const HOST: &str = "/opt/homebrew/lib/node_modules/@openai/codex/bin/codex-code-mode-host";

fn helper(group: &[&str]) -> Option<&'static str> {
    by_name(&tab_provider("codex", Protocol::Acp))
        .expect("Codex")
        .own_helper(group)
}

/// Codex starts it with its first command, in a process group of its own, and keeps it.
#[test]
fn the_code_runner_is_codexs_own() {
    assert_eq!(helper(&[HOST]), Some("Code runner"));
    assert_eq!(
        helper(&["codex-code-mode-host --stdio"]),
        Some("Code runner")
    );
}

#[test]
fn a_command_is_no_helper() {
    assert_eq!(helper(&[]), None);
    assert_eq!(helper(&["node vite"]), None);
    assert_eq!(helper(&["tail -f codex-code-mode-host"]), None);
    assert_eq!(
        helper(&[HOST, "node vite"]),
        None,
        "something else runs in it"
    );
}
