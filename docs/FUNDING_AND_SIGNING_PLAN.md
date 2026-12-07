# `fuxx-cli` Sponsorship, Payhip Integration & Zero-Cost Signing Plan

This document provides an explicit execution plan for:
1. **Part 1 — GitHub Sponsorship & Payhip Funding Setup:** Configuring `.github/FUNDING.yml`, setting up a dedicated Payhip sponsorship/support page (avoiding GitHub Sponsors' Indonesia payout restriction), and adding a `fuxx sponsor` CLI subcommand to fund the **$99/year Apple Developer Program** fee.
2. **Part 2 — Free & Subsidized Code Signing Alternatives:** Eliminating or deferring out-of-pocket signing costs via `homebrew-core` upstream bottles, `cargo install`, and SignPath Foundation before activating a paid Apple Developer membership.

---

## Part 1: Sponsorship & Payhip Monetization Plan ($99/yr Goal)

### 1.1 Why Payhip + `.github/FUNDING.yml`
* **GitHub Sponsors Limitation:** GitHub Sponsors does not support bank payouts in Indonesia.
* **Payhip Advantage:** Your existing Payhip seller account supports instant PayPal payouts, handles global VAT/sales tax compliance automatically, and lets you create both a **Pay-What-You-Want (PWYW) Sponsorship Listing** (e.g., `$5` minimum / suggested `$10`–`$25` "Apple Notarization Fund") and digital add-on products.

### 1.2 Step 1 — Configure Your Payhip Sponsorship Listing
1. Log into your **Payhip** seller dashboard and click **Products -> Add new product -> Digital Product** (or **Coaching / Support** listing).
2. **Title:** `Sponsor fuxx-cli — macOS Code Signing & Notarization Fund ($99/yr Goal)`
3. **Pricing:** Enable **Pay What You Want (PWYW)** with a minimum price of `$5` (or `$3`) and a suggested price of `$15`.
4. **Description Copy:**
   > `fuxx-cli` and `fuxx-completes` are free, open-source Rust developer tools (`MIT OR Apache-2.0`). 100% of contributions go directly toward covering the **$99/year Apple Developer Program** fee required to ship notarized, Gatekeeper-verified macOS binaries without security warnings.
5. **Thank-You File / Perks:** Attach a `SUPPORTERS.md` welcome note (or an optional custom terminal theme file) so buyers receive an instant digital deliverable and optionally leave their GitHub handle to be credited in `README.md` under **Sponsors**.
6. Copy the public Payhip product/store URL (e.g., `https://payhip.com/b/YOUR_CODE` or `https://payhip.com/fuxxdev`).

### 1.3 Step 2 — Add `.github/FUNDING.yml` to Enable the GitHub "Sponsor" Button
Placing `.github/FUNDING.yml` on the default branch activates the **Sponsor** button in the top bar of your GitHub repository. Note that GitHub requires custom URLs containing `:` to be wrapped in double quotes.

Create `.github/FUNDING.yml` in the root of both `fuxx-cli` and `fuxx-completes`:

```yaml
# .github/FUNDING.yml
# Displays the "Sponsor" button on GitHub pointing directly to Payhip
custom: ["https://payhip.com/fuxxdev"]
```

*(Replace `https://payhip.com/fuxxdev` with your exact Payhip storefront or sponsorship listing URL.)*

### 1.4 Step 3 — Add a `fuxx sponsor` Subcommand & Version Footer in Rust
Adding a lightweight `sponsor` command inside `fuxx-cli` makes funding discoverable directly inside the terminal without annoying popups or telemetry.

Add the subcommand to your `clap` CLI enum in `src/cli.rs` (or `src/main.rs`):

```rust
#[derive(clap::Subcommand, Debug)]
pub enum Commands {
    // ... existing subcommands ...

    /// Support fuxx-cli development and macOS binary notarization ($99/yr goal)
    Sponsor,
}
```

Handle the subcommand execution:

```rust
pub fn print_sponsor_info() {
    println!("Support fuxx-cli & fuxx-completes");
    println!("----------------------------------");
    println!("fuxx-cli is free and open-source (MIT OR Apache-2.0).");
    println!("Contributions fund the $99/yr Apple Developer certificate for");
    println!("notarized, Gatekeeper-verified macOS binaries.");
    println!();
    println!("Sponsor via Payhip: https://payhip.com/fuxxdev");
    println!("GitHub Repo:        https://github.com/fuxx-dev/fuxx-cli");
}
```

### 1.5 Step 4 — Add a Transparent Funding Goal Section to `README.md`
Include a short **Funding & Apple Notarization Goal** section near the bottom of `README.md`:

```markdown
## Sponsor & Support

`fuxx-cli` is free and open-source under `MIT OR Apache-2.0`. 

To ship signed and notarized macOS binaries that run out-of-the-box without Gatekeeper warnings, we are raising **$99/year** for an Apple Developer Program membership.

- **Sponsor via Payhip (Card / PayPal):** [https://payhip.com/fuxxdev](https://payhip.com/fuxxdev)
- **CLI Shortcut:** Run `fuxx sponsor` anytime in your terminal.
```

---

## Part 2: Free & Subsidized Signing Alternatives ($0 Out-of-Pocket)

Before spending $99/year on an Apple Developer account, use these zero-cost distribution and signing channels:

### 2.1 Homebrew Core Upstream Bottles (`$0` macOS Signing)
When a formula is accepted into official `homebrew/core` (as opposed to a personal third-party tap), Homebrew's CI builds and cryptographically signs the macOS bottles (`arm64` and `x86_64`) on Apple infrastructure at **zero cost to you**.

* **Eligibility Requirements for `homebrew/core`:**
  1. **License:** OSI-approved open-source license (`MIT OR Apache-2.0` already qualifies).
  2. **Build From Source:** Homebrew builds the crate from your tagged source archive using `cargo install *std_cargo_args` (do not download prebuilt binaries inside the formula).
  3. **Notability Threshold:** Homebrew requires public adoption evidence before accepting a new formula:
     * At least **75 GitHub stars**, **30 forks**, or **30 watchers** (or **225 stars / 90 forks / 90 watchers** if self-submitted by the repo owner).
     * Active upstream maintenance and tagged stable releases (`v0.1.0`, etc.).
* **Action Strategy:**
  1. Launch with a personal tap (`fuxx-dev/homebrew-fuxx`) immediately (no star minimum).
  2. Once `fuxx-cli` crosses **75+ GitHub stars**, have a community contributor submit—or once it reaches **225+ stars**, self-submit—a PR to `Homebrew/homebrew-core` so macOS users get signed bottles for free.

### 2.2 `crates.io` Source Builds (`cargo install fuxx-cli`)
Binaries compiled locally on a user's Mac via `cargo install fuxx-cli` are signed ad-hoc by the local Xcode Command Line Tools (`ld` on Apple Silicon) and **never trigger macOS Gatekeeper quarantine warnings**. Emphasize `cargo install fuxx-cli` as the primary installation method in `README.md` until your Payhip fund covers the Apple Developer fee.

### 2.3 SignPath Foundation (Free Code Signing for Open Source)
If you distribute Windows (`.exe` / `.msi`) or cross-platform release artifacts alongside macOS:
* **SignPath Foundation (`signpath.org`):** Provides free cryptographic code-signing certificates stored on cloud HSMs for open-source projects, integrating directly with GitHub Actions.
* **Eligibility Rules:**
  1. Strict OSI-approved open-source license (`MIT OR Apache-2.0`) with **no proprietary code** in the signed binary.
  2. Public, actively maintained repository with documented functionality and tagged releases.
  3. Build provenance verification (binaries must be built transparently from the public GitHub repo via CI/CD, not uploaded manually from a local machine).
* **Note on Apple:** Apple Gatekeeper notarization still requires an Apple Developer ID certificate (`$99/yr`), so SignPath covers Windows/artifact integrity while Payhip sponsorship covers the Apple Developer renewal.

### 2.4 Financial Trigger Rule (Zero-Risk Cash Flow)
1. **Phase A ($0 Spent):** Distribute via `cargo install fuxx-cli`, personal Homebrew tap (`fuxx-dev/homebrew-fuxx`), and unsigned GitHub Release tarballs (with `xattr -d com.apple.quarantine` documented for macOS users).
2. **Phase B (Payhip Balance >= $105):** Once your Payhip sponsorship page accumulates at least **$105 USD** (covering the $99 Apple Developer Program fee + currency conversion buffer), enroll in the Apple Developer Program and wire `apple-actions/import-codesign-certs` + `notarytool` into `.github/workflows/release.yml`.

---

## Execution Checklist

- [ ] Create Payhip PWYW sponsorship product (`$99/yr Apple Notarization Fund`) and copy public URL
- [ ] Add `.github/FUNDING.yml` to `fuxx-cli` and `fuxx-completes` pointing to your Payhip URL
- [ ] Implement `fuxx sponsor` subcommand in `fuxx-cli`
- [ ] Add the **Sponsor & Support** section and unsigned binary workaround note to `README.md`
- [ ] Publish `fuxx-cli` on `crates.io` (`cargo install fuxx-cli` avoids macOS Gatekeeper warnings)
- [ ] Apply to SignPath Foundation once GitHub Actions release builds are tagged
- [ ] Track GitHub stars toward `homebrew/core` threshold (75 stars external / 225 stars self-submitted)
- [ ] Activate Apple Developer Program ($99/yr) once Payhip sponsorship balance reaches $105+
