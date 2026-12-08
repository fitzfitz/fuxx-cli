# fuxx — Funding and Code Signing Plan

*Rewritten 2026-12-08. The first draft (2026-12-07) was written for the v1 CLI wrapper. fuxx is now a GPUI
`.app`, so most of the draft's steps no longer apply. This version keeps what still works, puts some steps off
until later, and lists what we are not doing, with the reasons.*

**Goal:** pay for the **Apple Developer Program ($99/year)** so **M12** can sign and notarize `fuxx.app` with a
Developer ID, and **M13** can add a Homebrew cask after it.

**Status:** a proposal. Funding isn't in the Scope note or the Roadmap yet. Nothing below is built until the
plan is changed to include it ([[12 - Scope]], [[40 - Roadmap]]).

---

## Where we are today (2026-12-08)

- fuxx ships as an unsigned, ad-hoc signed `fuxx.app` in a zip on GitHub Releases.
- The one-line installer (`curl -fsSL https://fuxx.fitzfitz.site/install | sh`) already avoids the Gatekeeper
  warning. curl doesn't mark the file as quarantined, and the installer checks the checksum, the version and
  the signature itself. **So there's already a $0 way to install without a warning.** The draft's "free
  signing" steps were mostly trying to solve this, and it's already solved.
- If you install by hand, you clear Gatekeeper once (System Settings → Privacy & Security → **Open Anyway**,
  or `xattr -dr com.apple.quarantine`). The README covers both.
- What the $99 buys: no warning for people who download the zip themselves, and the Homebrew cask (M13). It's
  nice to have, not a blocker.

---

## Now — needs no app code

1. **Try GitHub Sponsors first.** The draft said GitHub Sponsors doesn't support Indonesia. GitHub's docs say
   it does (added July 2022). Sign up and check two things in the Sponsors settings: (a) payouts reach you,
   (b) whether they go through Stripe or GitHub's manual payouts. Why it's the first choice: as far as we know
   (not confirmed), GitHub takes no fee on a personal account; it has monthly sponsors, which suits a yearly
   fee; and it's built into GitHub.
2. **Payhip as the backup** — live at https://payhip.com/b/k5GcZ since 2026-12-08 (for one-time card or PayPal payments, or the main option if GitHub Sponsors fails
   step 1):
   - A pay-what-you-want listing ("0+" or a $3–5 minimum, $10–15 suggested).
   - Costs: the free plan takes 5% per sale, plus Stripe or PayPal's cut (about 2.9% + 30¢).
   - Payhip collects and pays EU and UK VAT on digital products. US, Canadian and Australian sales tax stays
     the seller's job.
   - Every payment is a one-off; nothing renews.
   - Description: *"fuxx is a free, open-source (MIT OR Apache-2.0) terminal for AI coding agents.
     Contributions pay the $99/year Apple Developer fee so fuxx can ship signed and notarized."*
3. **`.github/FUNDING.yml`** with whichever of these exist (this adds the Sponsor button on the repo):
   ```yaml
   github: [fitzfitz]                         # if step 1 works
   custom: ["https://payhip.com/b/k5GcZ"]       # live since 2026-12-08
   ```
   The same file can go in `fuxx-completes`.
4. **A short "Support fuxx" section in the README**, below Install: the goal ($99/year for signing), the
   links, and one line saying the warning-free installer already exists.
5. **When to pay:** once the fund reaches **about $105** (the $99 fee plus a margin for currency conversion),
   join the Apple Developer Program and start M12.

---

## Deferred

| What | Waits for | Why |
|---|---|---|
| **Developer ID signing and notarization** (`notarytool` in `release.yml`) | M12, once the fund reaches about $105 | It's already planned as M12. Funding only decides when. |
| **Homebrew cask** | M13, after M12 | Homebrew is disabling casks that fail Gatekeeper in its official tap (announced in 5.0.0, targeted for September 2026), and it deprecated `--no-quarantine`. An unsigned fuxx cask can't go there. A personal tap would work but adds little over the one-line installer. |
| **A "Support fuxx" link inside the app** (e.g. in the fuxx or Help menu) | A Scope change, if you want it | It's app UI, which isn't in the written plan. If it's added, it should be a menu item, not a pop-up or a reminder. |

---

## Not doing (and why)

| Draft step | Why not |
|---|---|
| **A `fuxx sponsor` CLI subcommand** (clap) | Written for the v1 CLI wrapper. fuxx is a GUI app now. A sponsor link belongs in the README and repo, and in a menu if the Scope ever allows it. |
| **Publishing to crates.io / `cargo install`** as the main install | Can't be done: crates.io rejects crates with git dependencies, and fuxx uses GPUI as a pinned git dependency. The crate is also named `fuxx`, not `fuxx-cli`. Even if it could, `cargo install` gives a bare binary without `fuxx.app`. Native notifications (M11c) and the updater need the bundle. |
| **A homebrew-core formula** for free signed bottles | homebrew-core is for command-line formulae built from source; a GUI app goes in a cask. Its bottles aren't Developer ID signed or notarized either. They just aren't quarantined, which the one-line installer already does. |
| **SignPath Foundation** | It signs Windows binaries. Windows is out of scope ([[12 - Scope]]), and it doesn't help on macOS. |
| **Counting stars toward Homebrew's notability bar** | Only matters for homebrew-core, which we aren't using. |

---

## Checklist

- [ ] Sign up for GitHub Sponsors; check that payouts work, and how they're paid
- [x] Payhip pay-what-you-want listing created (live 2026-12-08, "3+": $3 minimum): https://payhip.com/b/k5GcZ
- [ ] Change the plan (Scope + Roadmap) to include funding, then add `FUNDING.yml` (fuxx-cli, fuxx-completes)
      and the README "Support fuxx" section
- [ ] Fund reaches about $105 → join the Apple Developer Program → start M12
- [ ] After M12: M13 Homebrew cask

## Sources (checked 2026-12-08)

- About GitHub Sponsors (supported regions): https://docs.github.com/en/sponsors/getting-started-with-github-sponsors/about-github-sponsors
- GitHub Sponsors in 30 new regions, incl. Indonesia (2022): https://github.blog/changelog/2022-07-28-github-sponsors-available-in-30-new-regions
- Payhip pricing: https://payhip.com/pricing
- Homebrew 5.0.0 (Gatekeeper casks, `--no-quarantine`): https://brew.sh/2025/11/12/homebrew-5.0.0
- Homebrew 6.0.0: https://brew.sh/2026/06/11/homebrew-6.0.0/
- Homebrew deprecating, disabling and removing: https://docs.brew.sh/Deprecating-Disabling-and-Removing
