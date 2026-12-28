use crate::providers::Provider;
use crate::providers::claude::CLAUDE;

/// Claude Code 2.1.358's git monitor as `ps` shows it (recorded 2026-12-28, its long `-c` list cut): the shell it runs
/// in, git, and the second shell that ends both when Claude goes away.
const WRAPPER: &str = "/bin/sh -c exec 3<&0; \"$@\" & watcher=$!; (read -r _ <&3; kill 0) & stopper=$!; \
    wait $watcher; kill $stopper sh /opt/homebrew/bin/git -c protocol.ext.allow=never -c core.hooksPath=/dev/null \
    -c core.fsmonitor= -c core.safecrlf=false fsmonitor--daemon run";
const GIT: &str = "/opt/homebrew/bin/git -c protocol.ext.allow=never -c core.hooksPath=/dev/null \
    -c core.fsmonitor= -c core.safecrlf=false fsmonitor--daemon run";

#[test]
fn the_git_monitor_is_claudes_own() {
    assert_eq!(
        CLAUDE.own_helper(&[WRAPPER, GIT, WRAPPER]),
        Some("Git file monitor")
    );
}

#[test]
fn anything_else_is_no_helper() {
    assert_eq!(CLAUDE.own_helper(&[]), None);
    assert_eq!(CLAUDE.own_helper(&["/bin/zsh -c npm run dev"]), None);
    assert_eq!(
        CLAUDE.own_helper(&[WRAPPER, GIT, WRAPPER, "node vite"]),
        None,
        "something else runs in it"
    );
    assert_eq!(
        CLAUDE.own_helper(&[WRAPPER, WRAPPER]),
        None,
        "no git runs in it"
    );
}

/// Claude's native path asks Claude too; an agent with no such helper says none.
#[test]
fn the_native_path_asks_its_twin() {
    use crate::providers::by_name;
    use crate::providers::protocol::{Protocol, tab_provider};
    let native = |agent| by_name(&tab_provider(agent, Protocol::Acp)).unwrap();
    assert_eq!(
        native("claude").own_helper(&[WRAPPER, GIT, WRAPPER]),
        Some("Git file monitor")
    );
    assert_eq!(native("gemini").own_helper(&[WRAPPER, GIT, WRAPPER]), None);
}
