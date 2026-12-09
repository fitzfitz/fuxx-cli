#!/usr/bin/env bash
# The size budget (architecture rule 11, docs/05-Agentic-Workflow/50 - Agentic Workflow.md): run in each task's gate.
# Since Arch 1 the rules live in `cargo xtask size` (xtask/src/size.rs): against the branch's merge base with
# BASE (default master), a .rs file ADDED on the branch fails over 800 lines and warns over 400; an existing
# file that grew by more than 50 lines net fails; a file moved with `git mv` is judged against its old size;
# test files (tests.rs, *_tests.rs, tests/) are exempt. Exit 1 on any FAIL.
# Usage: scripts/check-file-size.sh [BASE]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
exec cargo xtask size "$@"
