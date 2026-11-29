#!/bin/sh
# Install (or update) fuxx on this Mac in one line:
#
#   curl -fsSL https://fuxx.fitzfitz.site/install | sh
#
# It downloads the latest release's zip from GitHub, checks it the way fuxx's own updater does
# (the release's SHA-256, exactly one fuxx.app, fuxx's bundle id, the release's version, an
# intact signature), puts fuxx.app in /Applications (or ~/Applications when /Applications isn't
# writable), clears macOS's "downloaded from the internet" flag so there's no "Open Anyway"
# step, and opens it. A running fuxx is asked to quit first, unless this runs in a fuxx terminal
# (FUXX_SESSION is set): quitting would close the terminal running it, so the new app is put in
# place under the running one (as fuxx's own updater does) and you quit and reopen it yourself.
# Any failed check stops it with the reason, and the fuxx you had stays as it was.
#
# For its tests only (scripts/test_install.py): FUXX_API (the release JSON's URL), FUXX_DEST (the
# folder), FUXX_NO_OPEN=1 (neither quit nor open an app).
#
# Everything runs from `main` on the last line, so a download cut short runs nothing.

set -eu

BUNDLE_ID="io.github.fitzfitz.fuxx"

say() { printf 'fuxx: %s\n' "$*"; }
fail() {
	printf 'fuxx: %s\n' "$*" >&2
	exit 1
}

# The release JSON's tag, the fuxx-<version>.zip asset's URL and its digest, one per line.
release_fields() {
	osascript -l JavaScript -e '
function run(argv) {
  var d = JSON.parse(argv[0]);
  var zip = (d.assets || []).filter(function (a) { return /^fuxx-.*\.zip$/.test(a.name); })[0];
  if (!d.tag_name || !zip) return "";
  return [d.tag_name, zip.browser_download_url, zip.digest || ""].join("\n");
}' "$1"
}

plist_value() {
	/usr/libexec/PlistBuddy -c "Print :$2" "$1/Contents/Info.plist" 2>/dev/null || true
}

running() {
	[ "$(osascript -e "application id \"$BUNDLE_ID\" is running" 2>/dev/null)" = "true" ]
}

main() {
	[ "$(uname -s)" = "Darwin" ] || fail "fuxx is a macOS app; this installs it on a Mac."

	api="${FUXX_API:-https://api.github.com/repos/fitzfitz/fuxx-cli/releases/latest}"
	dest="${FUXX_DEST:-/Applications}"
	if [ ! -w "$dest" ]; then
		dest="$HOME/Applications"
		mkdir -p "$dest"
	fi

	work=$(mktemp -d -t fuxx-install)
	trap 'rm -rf "$work"' EXIT INT TERM

	say "finding the latest release"
	json=$(curl -fsSL -H "Accept: application/vnd.github+json" "$api") ||
		fail "couldn't reach GitHub's release page."
	fields=$(release_fields "$json") || fail "couldn't read the release."
	[ -n "$fields" ] || fail "the latest release has no fuxx zip."
	tag=$(printf '%s\n' "$fields" | sed -n 1p)
	url=$(printf '%s\n' "$fields" | sed -n 2p)
	digest=$(printf '%s\n' "$fields" | sed -n 3p)
	version=${tag#v}
	expected=$(printf '%s' "${digest#sha256:}" | tr 'A-F' 'a-f')
	case "$digest" in
	sha256:*) ;;
	*) fail "the release gives no checksum for its zip; not installing it." ;;
	esac

	say "downloading fuxx $version"
	curl -fsSL -o "$work/fuxx.zip" "$url" || fail "the download failed."
	actual=$(shasum -a 256 "$work/fuxx.zip" | cut -d' ' -f1)
	[ "$actual" = "$expected" ] || fail "the download is damaged (checksum); nothing was installed."

	say "checking it"
	mkdir "$work/unpacked"
	ditto -x -k "$work/fuxx.zip" "$work/unpacked" || fail "couldn't unpack the zip."
	apps=$(find "$work/unpacked" -maxdepth 1 -name '*.app' | wc -l | tr -d ' ')
	[ "$apps" = "1" ] || fail "the zip holds $apps apps, not one."
	new="$work/unpacked/fuxx.app"
	[ -d "$new" ] || fail "the zip holds no fuxx.app."
	id=$(plist_value "$new" CFBundleIdentifier)
	[ "$id" = "$BUNDLE_ID" ] || fail "not fuxx (${id:-no bundle id}); nothing was installed."
	got=$(plist_value "$new" CFBundleShortVersionString)
	[ "$got" = "$version" ] || fail "version $got instead of $version; nothing was installed."
	codesign --verify --deep --strict "$new" 2>/dev/null ||
		fail "the app's signature is broken; nothing was installed."

	target="$dest/fuxx.app"
	inside="${FUXX_SESSION:-}"
	if [ -z "$inside" ] && [ -z "${FUXX_NO_OPEN:-}" ] && running; then
		say "quitting the running fuxx"
		osascript -e "tell application id \"$BUNDLE_ID\" to quit" >/dev/null 2>&1 || true
		waited=0
		while running; do
			[ "$waited" -lt 20 ] || fail "fuxx didn't quit; quit it and run this again."
			sleep 0.5
			waited=$((waited + 1))
		done
	fi

	say "installing to $dest"
	# As fuxx's updater names it: a new fuxx deletes it once started.
	old="$dest/fuxx.app.previous"
	rm -rf "$old"
	if [ -e "$target" ]; then
		mv "$target" "$old" || fail "couldn't move the current fuxx aside."
	fi
	if ! mv "$new" "$target"; then
		[ -e "$old" ] && mv "$old" "$target"
		fail "couldn't put fuxx in $dest; the fuxx you had is back."
	fi
	# Inside fuxx the old app is still running: it stays until fuxx is reopened.
	[ -n "$inside" ] || rm -rf "$old"
	xattr -dr com.apple.quarantine "$target" 2>/dev/null || true

	say "fuxx $version is in $dest"
	if [ -n "$inside" ]; then
		say "quit fuxx and open it again to use $version."
	elif [ -z "${FUXX_NO_OPEN:-}" ]; then
		open "$target"
	fi
}

main "$@"
