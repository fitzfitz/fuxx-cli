#!/usr/bin/env bash
# The per-task gate (docs/05-Agentic-Workflow/50 - Agentic Workflow.md, "Checking UI work"), in one
# command so no step is forgotten: the workspace's tests, both clippy runs with every warning an
# error (the workspace has none since Arch 2c, 2026-12-14; a new one fails here, not in a later
# milestone), formatting, the file-size budget, cargo-deny's bans, cargo-machete (no dependency a crate
# no longer uses; M11bg, 2026-12-14: five were left by the Arch moves), the screenshot scenes' own tests
# (their sources must exist), then the build folder pruned. Each step's output is kept in
# target/gate/<step>.txt; the summary says PASS or FAIL per step. Exit 1 if any step failed.
# Usage: scripts/gate.sh
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2

out=target/gate
mkdir -p "$out"
failed=0

step() {
    local name=$1
    shift
    if "$@" >"$out/$name.txt" 2>&1; then
        echo "PASS $name"
    else
        echo "FAIL $name (see $out/$name.txt)"
        failed=1
    fi
}

step test cargo test --workspace --no-fail-fast
step clippy cargo clippy --workspace --all-targets -- -D warnings
step clippy-ui-shots cargo clippy -p fuxx --all-targets --features ui-shots -- -D warnings
step fmt cargo fmt --all --check
step file-size scripts/check-file-size.sh
step deny cargo deny check bans
step machete cargo machete
step scenes cargo test -p fuxx --features ui-shots ui_shots::
scripts/prune-target.sh >"$out/prune.txt" 2>&1

exit "$failed"
