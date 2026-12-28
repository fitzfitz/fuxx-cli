#!/usr/bin/env bash
# Deletes fuxx's stale object files from the build folder. On macOS a dev build keeps its debug
# info in the compiler's object files (split-debuginfo "unpacked"), so cargo leaves them beside
# what it built, in target/<profile>/build/<crate>/<hash>/out (cargo 1.100's layout); every rebuild
# adds a new set under new names and the old ones stay (74 GB in a day and a half, found
# 2026-11-23). Each binary lists the object files it uses (its OSO entries; a library's are listed
# inside its .rlib, never as loose files): an object file of ours that no binary lists is deleted.
# Files newer than the newest binary are kept (a build may be writing them), and a folder whose
# binaries can't all be read is left alone. Prints what it removed; fails if there is a built fuxx
# but no binary where cargo should have put it. Tests: scripts/test_prune_target.py. bash 3.2-safe.
set -u -o pipefail  # a failed `nm` read must not look like an empty list
cd "$(dirname "$0")/.." || exit 1

# The names of the object files the binary $1 uses, into a file of its own in $2.
used_by() {
  nm -ap "$1" 2>/dev/null | sed -n 's/^.* OSO .*\///p' >"$(mktemp "$2/XXXXXX")"
}
export -f used_by

size_mb() { du -sm target 2>/dev/null | awk '{print $1}'; }

[ -d target ] || { echo "prune-target: no build folder"; exit 0; }
before=$(size_mb)
removed=0
found=0
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for build in target/*/build target/*/*/build; do
  [ -d "$build" ] || continue
  # Every workspace crate is `fuxx`, `fuxx-…` or `xtask`; other packages keep no debug info.
  ours=()
  for crate in "$build"/fuxx "$build"/fuxx-* "$build"/xtask; do
    [ -d "$crate" ] && ours+=("$crate")
  done
  [ "${#ours[@]}" -gt 0 ] || continue
  find "${ours[@]}" -path '*/out/*' -type f -perm +111 ! -name '*.*' >"$tmp/binaries"
  [ -s "$tmp/binaries" ] || continue
  found=1
  newest=""
  while IFS= read -r bin; do
    if [ -z "$newest" ] || [ "$bin" -nt "$newest" ]; then newest="$bin"; fi
  done <"$tmp/binaries"
  rm -rf "$tmp/lists" && mkdir "$tmp/lists"
  tr '\n' '\0' <"$tmp/binaries" |
    xargs -0 -P 8 -n 1 bash -c 'set -o pipefail; used_by "$1" "$0"' "$tmp/lists" || continue
  find "$tmp/lists" -type f -exec cat {} + >"$tmp/used"
  find "${ours[@]}" -path '*/out/*' -type f -name '*.rcgu.o' ! -newer "$newest" |
    awk -F/ -v used="$tmp/used" 'BEGIN { while ((getline name < used) > 0) keep[name] } !($NF in keep)' >"$tmp/stale"
  removed=$((removed + $(wc -l <"$tmp/stale")))
  tr '\n' '\0' <"$tmp/stale" | xargs -0 rm -f
done
if [ "$found" = 0 ] && [ -x target/debug/fuxx ]; then
  echo "prune-target: a fuxx is built, but no binary is under target/*/build: has cargo's layout changed?" >&2
  exit 1
fi
echo "prune-target: removed $removed stale object files; target $before MB -> $(size_mb) MB"
