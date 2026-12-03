#!/usr/bin/env bash
# The size budget (architecture rule 11, docs/05-Agentic-Workflow/50 - Agentic Workflow.md): run in each task's gate.
# Against the branch's merge base with BASE (default master), for .rs files under src/ and crates/:
#   - a file ADDED on the branch: over 800 lines FAILS, over 400 WARNS (test files are exempt: tests.rs, tests/)
#   - an existing file that GREW by more than 50 lines net FAILS (new logic goes in a new file)
# Counts the working tree, untracked files included. Exit 1 on any FAIL.
# Usage: scripts/check-file-size.sh [BASE]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=$(git merge-base HEAD "${1:-master}")
fail=0

is_test() { [[ $1 == */tests.rs || $1 == */tests/* ]]; }

# Added files: committed on the branch, staged or not, and untracked.
added=$( { git diff --name-only --diff-filter=A "$base" -- 'src/*.rs' 'crates/*.rs'
           git ls-files --others --exclude-standard -- 'src/*.rs' 'crates/*.rs'; } | sort -u)
for f in $added; do
  [[ -f $f ]] || continue
  is_test "$f" && continue
  n=$(wc -l < "$f" | tr -d ' ')
  if (( n > 800 )); then echo "FAIL $f: $n lines (new file, cap 800)"; fail=1
  elif (( n > 400 )); then echo "WARN $f: $n lines (new file, soft cap 400)"; fi
done

# Existing files: net growth since the base.
while read -r plus minus f; do
  [[ $plus == - ]] && continue  # binary
  grep -qxF "$f" <<< "$added" && continue
  growth=$(( plus - minus ))
  if (( growth > 50 )); then echo "FAIL $f: grew by $growth lines (existing file, cap +50)"; fail=1; fi
done < <(git diff --numstat "$base" -- 'src/*.rs' 'crates/*.rs')

(( fail == 0 )) && echo "file sizes ok"
exit "$fail"
