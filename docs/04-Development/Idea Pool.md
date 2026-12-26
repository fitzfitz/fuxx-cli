---
tags: [development, ideas]
---

# Idea Pool

Ideas talked through and parked: **not planned, not in [[12 - Scope]], not on the [[40 - Roadmap]]**. Each keeps
what was decided and found, so picking it up later starts where we stopped. Picking one up means a brainstorm, then
a Scope change, then a milestone. Newest at the top.

---

## Richer content to and from Native agents (parked 2026-12-26)

From reading ACP's content page (agentclientprotocol.com/protocol/v1/content, read 2026-12-13). Your call: "we might
use it later, not as milestone". Two separate ideas; either can be picked up alone.

1. **Show what the agent sends back besides text.** Images, and links to files you can click. Today `ContentBlock`
   (`crates/fuxx-acp/src/wire/updates.rs`) reads only `text`: any other block in a reply is dropped without a trace,
   and in a tool call it becomes `ToolContent::Other`, which fuxx doesn't show.
2. **Send `@` files with their text inside** (an embedded `resource` block), which the page calls the preferred way to
   give context. Today each `@` file goes as a `resource_link` (M11ay), so the agent has to open the file itself. Only
   for agents that report `promptCapabilities.embeddedContext`, which fuxx doesn't read yet (`PromptCapabilities` has
   only `image`); the link stays for the rest.

**Found:** every agent must take `text` and `resource_link` in a prompt; `image`, `audio` and embedded `resource` each
need the agent's capability. The page calls agent content untrusted, so idea 1 has to be careful with links and images
it loads.

**Not checked:** which of our agents really send images or links back, and which report `embeddedContext`. Check that
first: it decides whether either idea is worth building.

## Flying fuxx from the web (parked 2026-12-11)

**The idea:** a third way into Flying fuxx (after Telegram, M11bh, and Discord, M11bi): a web page you open in any
browser to keep talking to your agent tabs, while the agents keep running on your Mac. Your words: "the website is
live but the weight pressure is on the user's laptop". **Why:** "my users might not have telegram or discord to
install so remote is impossible for them". Your call to park it: "we should just drop this for now" (2026-12-11).

**Decided so far:**
- The same feature set as the Telegram design (final outputs, errors, permission questions, plans to approve,
  `/status` `/tasks` …): another adapter on the same core, not a bigger remote fuxx.
- **A relay of your own on Cloudflare** (your pick after weighing Tailscale and "our own tunnel"): the Mac connects
  out to a Worker + Durable Object; the page is served from Cloudflare; only small messages pass, **encrypted between
  the Mac and the browser** so the relay can't read them; pairing by a QR code, no accounts. Same-wifi direct path as
  an extra, like Orca's.
- **Cloudflare free plan first**, for you alone; **users pay $5** for using the hosted relay. Switch Cloudflare to its
  $5/month plan once sales come in (the free plan stops for everyone until 00:00 UTC when a daily limit runs out).
- **Not against "free and open source" or the tips**, if: the app and the relay's code stay open (anyone may host
  their own relay), the $5 pays for your hosting, tips and the purchase stay two separate Payhip listings, and the
  README says so plainly. A link inside the app is its own Scope change.

**Still open:** the $5 once (my pick: a key that never expires, the relay checks it) or every month (renewals,
lapses, a grace period). Whether Payhip can issue licence keys (not checked). Measuring how long a Durable Object
stays awake per message (decides whether the free plan covers ~200 or ~2,000 users).

**Found (2026-12-11):**
- **Orca's relay** (orca.dev/docs/mobile): Orca's own servers (`relay.onorca.dev`, regional), sign-in required, the
  Mac connects out, LAN/Tailscale as a direct path; no end-to-end encryption claimed; a native phone app plus a web
  client served through the pairing.
- **Cloudflare** (developers.cloudflare.com pricing and limits pages, updated Nov–Dec 2026): Durable Objects are on
  the free plan (SQLite-backed): 100,000 requests/day, 13,000 GB-s/day, reset 00:00 UTC. Incoming WebSocket messages
  bill 20:1, outgoing are free. **With the WebSocket Hibernation API an idle connected socket costs no duration**;
  without it one always-connected Mac uses ~11,000 GB-s/day. Paid plan: $5/month, 1M DO requests and 400,000 GB-s
  included, then $0.15/M and $12.50/M GB-s. A relay deploy drops its sockets (fuxx reconnects).
- **Tailscale** (tailscale.com/kb/1223/funnel): Funnel is free on every plan and needs nothing on the phone, but each
  user installs Tailscale, makes an account and approves Funnel; beta; unstated bandwidth limits; the Personal plan
  is non-commercial; the docs contradict themselves on Funnel with the standard Mac app. Set aside: the setup is the
  same hurdle as installing Telegram.
- **A general tunnel** (ngrok-style, every request to the Mac): set aside: more traffic, the relay could read it
  unless encrypted again, and an open tunnel on your domain invites abuse.
- **Payhip**: 5% per sale plus the card or PayPal fee (about 2.9% + 30¢): about $4.30 kept from $5.

## Live output of background shells (offered 2026-12-11, not decided)

Claude can't show a running command's output: its SDK (0.3.333) reports only the seconds a command has run, and the
whole output comes with its result. **Corrected 2026-12-13** ([[Input - Background Shells Research]], real runs): Claude's
ACP adapter (0.114.0) streams `terminal_output_delta` for *foreground* commands only, to a client that declares
`_meta.terminal_output_delta`; a background shell's output isn't streamed in ACP v1 (only in the adapter's v2 core).
Of the agents, only Codex pushes a background shell's output live (`outputDelta`). Left out of M11bj's background
shells (your "go" to that pick, 2026-12-13); still your call later.
