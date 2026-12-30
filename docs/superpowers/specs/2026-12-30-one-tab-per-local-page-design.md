# One tab per local page, refreshed when an agent opens it again

**Status:** approved 2026-12-30 ("setuju, langsung kerjain sebagai chore"). A chore.

## Why

Your words: "tiap kali si agent update mockup dan buka di browser, selalu new tab padahal tinggal refresh aja yang udah kebuka" (each time an agent
updates a mockup and opens it in the browser it is a new tab, when the open one only needs a refresh).

Two causes, seen in this repo's own session:

1. A tab counts as "already open" only when its address is the same to the letter, and only in the pane links go to. `page.html?v=3` and
   `page.html#at=c` are other addresses, so other tabs.
2. A tab that was found was shown but not loaded again. So agents add `?v=3` to be sure of the new page, which leads back to 1.

## What you get

When a program or an agent opens a page on disk (`open page.html`, a `file://` address):

- **The same file is the same tab**, whatever follows `?` or `#`, anywhere in the workspace. With more than one, the one in the pane links go to,
  else the last used.
- **It loads again**, at the address the agent gave, and its pill flashes.
- Your focus stays where it is. A tab you closed opens anew, as today.

**What it costs you:** an agent can't put two versions of one file side by side any more. It needs two files for that.

## Unchanged

- Web pages and localhost: `?id=1` and `?id=2` can be two pages there, and a refresh can lose what you typed in a form.
- A link you click, and Open Links In → Your default browser.

## Approaches

| | For | Against |
|---|---|---|
| **By file, then load again (your pick)** | Fixes both causes; agents need to know nothing | Two versions of one file can't be side by side |
| Watch the file and refresh by itself | No `open` needed | Refreshes half-written pages; work of its own |
| Tell agents to use `browser_do reload` | No code | Each agent has to remember, and `open` still makes tabs |

## For the builder

- `address::same_local_page` (pure), a `LinkPlace::Refresh(TabId)` from `link_place`, `Engine::show_again(url)`.
- WebKit doesn't load again when only the `#` changes: `show_again` has to. The browser probe checks it on real pages, a changed stylesheet too.

## Your check

Ask an agent to change a mockup and open it, twice: one tab, the new page each time, your focus where it was.

## As built (2026-12-30)

As designed, with three additions from the review: the page waits while you write a comment on it, kept comments belong to the file whatever its
`?…`, and with the page in the agent's own pane it loads behind the chat. The rest is in note 126, "Chores (2026-12-30): one tab per local page".
