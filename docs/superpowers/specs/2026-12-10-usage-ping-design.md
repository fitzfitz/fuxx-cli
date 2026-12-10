# Usage ping — design

Status: **draft 2026-12-10**, waiting on your approval. Not yet in [[12 - Scope]] or [[40 - Roadmap]]; on approval it
gets a Scope line, a Roadmap entry (placement is your call) and a milestone number. Small milestone.

## Why

Your words: "a lightweight telemetry to know if I have users installed or using the app with less policy needed from
the macos"; "record installs and usage in 1 computer, nothing else for now, just simply to get the real user's data
usage and counting".

Today you can't tell whether anyone uses fuxx. GitHub's release download counts say how often a zip was fetched, not
whether fuxx runs anywhere.

## What success looks like

- You can answer, with SQL in the Cloudflare dashboard: how many machines have ever run fuxx (installs), and how many
  ran it on a given UTC day / week / month (usage), by fuxx version and macOS version.
- Every user is told once, in plain words, exactly what is sent, and can turn it off in Settings.

## Goals

1. **One random ID per machine**, made on first launch, stored in fuxx's settings folder. Never derived from hardware,
   never changes (also not when the switch goes off and back on).
2. **A day counts as used** when fuxx was open for at least 5 seconds during that **UTC** day. fuxx records the date.
3. **One ping a day**, on the update check's timer (10 s after launch, then every 24 h, `updater.rs:34-36`), sent with
   the same `/usr/bin/curl` off the UI thread. Body:
   `{"id":"<random>","app":"0.14.1","macos":"26.5","days":["2026-12-08","2026-12-09"]}`.
4. **Offline-safe:** used dates wait locally (at most 30, oldest dropped) and go with the next ping; they're cleared
   only after the server confirms it saved them. Failures are silent and retry next day; the app never waits on it.
5. **On by default, told honestly:**
   - a one-time notice (welcome card for new users, once after the update for existing ones) listing the fields and
     saying how to turn it off;
   - Settings: an on/off switch and **"Show what's sent"**, which shows the exact JSON of the next ping, built by the
     same code that sends it; turning it off deletes the waiting dates and stops all pings;
   - a "Telemetry" entry on the landing site with the same field list.
6. **Server:** a small Cloudflare Worker, in its own folder in `fuxx-landing`, at a subdomain like
   `telemetry.fuxx.fitzfitz.site`. It checks the body (ID format, version strings, dates not in the future and not
   older than 30 days) and writes to **D1**: `machines` (id, first_seen, last_seen, app, macos) and `days` (id, date,
   unique on both, so a date sent twice counts once). It answers OK only after the write.

## Non-goals

- Anything about what the user does in fuxx: no commands, files, paths, agents, features, crash reports, durations.
- Dashboards or charts (SQL in the Cloudflare dashboard for now).
- A third-party analytics service.

## Anti-goals (a failure even if it works)

- The ping ever carries anything beyond the four fields, or "Show what's sent" ever differs from what's sent.
- The app stalls, shows an error, or retries in a loop because the server is down or the Mac is offline.
- The same machine counted twice.

## Constraints

- No new Rust crate: reuse the updater's curl path and timer.
- No macOS permission or entitlement is involved (plain HTTPS, like the update check).
- The Worker must not store IP addresses or user agents.
- Cloudflare free tier is enough (one write per machine per day).
- Architecture rules for new code apply (the pure parts — the ID, the date list, the body — testable without network).

## Approaches

- **A. Own Cloudflare Worker + D1 — picked by you ("Id recommend A").** Your data, your account, free, no new crate,
  handles offline dates as designed. Cost: no ready-made charts.
- **B. A hosted analytics service (PostHog or similar).** Charts on day one, but a third company gets every ping,
  which weakens the "anonymous, to fuxx's own server" promise, and its event model fits the offline date list poorly.
- **Ruled out:** Aptabase (its ID resets daily, so it can't count machines); GitHub download counts alone (downloads,
  not use — still worth looking at alongside A).

## Decided by you

On by default; tell users exactly what's sent; "used" = open ≥ 5 s; UTC dates (after we weighed local dates);
approach A.

## My calls (correct any)

- 30-day cap on waiting dates; the Worker lives in `fuxx-landing`; the ID survives off/on; turning it off deletes
  waiting dates; Settings "Show what's sent"; the Worker stores no IPs.

## Left to the builder

- Exact file names/modules, the subdomain name, the D1 schema details, the notice's final wording, how "Show what's
  sent" is laid out.
