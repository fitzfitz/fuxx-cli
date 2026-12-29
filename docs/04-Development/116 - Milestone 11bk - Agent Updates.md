---
tags: [milestone]
---

# 116 - Milestone 11bk - Agent Updates

**Status:** 🟡 **built, reviewed, merged to master and pushed** 2026-12-26 (your "oke gas, tulis plan terus langsung bangun
M11bk", then "gass"), released in v0.18.0 (2026-12-29, your "langsung tag aja"), waiting for your check on the Mac. Before Arch 3d (your "boleh, sebelum Arch 3d, auto-update nyala dari awal").

- Design: `docs/superpowers/specs/2026-12-26-agent-updates-design.md`
- Plan: [[M11bk Plan - Agent Updates]]
- Before it: [[115 - Milestone Arch 3c - Shell Parts]]. Next: [[117 - Milestone Arch 3d - Behind the Shell]], then M11bf.

## What it is

Settings → Agents shows each agent's version and updates it, by itself unless you turn that off, and never while one of
its tabs works. When an agent offers a new model, a banner above the box says so, with Use it. Claude (its adapter),
Codex, OpenCode and agy.

## Checklist

- [x] Design, builder-checked
- [x] Your word on the design (2026-12-26)
- [x] Plan (six tasks)
- [x] Build
- [x] One whole-branch review and its fixes
- [ ] Your check on the real Mac

## What was built

- **The rules** (`fuxx-agent`: `updates/`, `model_news`): who owns a program, what to offer, one update from start to end,
  what makes a model new. Each provider says its own facts; nothing generic names an agent.
- **The app** (`agent_updates/`): the check, the page's group, one update at a time, the state file
  (`agent-updates.json`). A tab sleeps through its agent's update and goes on in the same conversation after it.
- **The banner** above the box and "New" in the model menu.
- **Tried for real:** Codex on your Mac went from 0.174.0 to 0.180.0 in 4.6 s through fuxx's own code, and gave its models
  without opening a conversation. The other three were updated only by stand-ins.

## Review and fixes

One whole-branch review (Opus): no Critical, five Important, ten Minor, one older bug. All fixed, the bugs each with a
test that fails without its fix.

- After an update, fuxx could send the chips in your box by itself. Now only you send them.
- A failed or undone update was forgotten at the next check. The row now keeps saying it, over restarts too.
- An update that waited could go back to an older version than you had installed meanwhile.
- A model you cleared came back from another account, or from the other way of talking to the agent.
- Quitting fuxx during an update left the new version unchecked. The next start now checks it, and undoes it if needed.
- Older bug: after a sign-in, an asleep tab asked for the same check again and again and never started. Fixed.

## Your check

On the real Mac, from the app bundle:

- **Settings → Agents:** each installed agent with its version; Check now; the switch. Press Update on one that has a
  newer version.
- **While it updates:** send a message in one of its tabs: it says "Updating …", then goes once, in the same conversation.
  With one of its tabs at work, the row says "Waiting for 1 tab to finish" and nothing sleeps.
- **By itself:** leave the switch on with an older version installed: about 30 seconds after launch it is updated.
- **A new model:** when an agent lists one, the banner above the box; Use it, × and See models; it is gone in the other tabs.
