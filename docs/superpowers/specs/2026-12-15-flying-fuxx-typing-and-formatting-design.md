# Flying fuxx: typing sign and formatted answers (chore after M11bh)

**Status:** approved 2026-12-15 (your "approved, go ahead as chore"). Size: a small change, two chores under note 107.

## Why

Your words: "is it possible when the agent is loading/cultivating/orchestrating, it shows typing on the telegram chat?
(put the same behaviour in discord plan if possible)" and "it doesn't format good in the chat" (a screenshot of an
answer with raw `**bold**` and `1.` markers). On the phone you can't tell a working tab from a stuck one, and answers
read worse than at the Mac.

## Goals

1. While a remote tab's agent is working, its topic shows "typing…".
2. Answers, questions and plan previews show formatted: bold, italic, inline code, code blocks, links, headings,
   lists, quotes; a table as a fixed-width block.
3. M11bi (Discord) gets the same typing sign; Discord shows markdown itself, so answers go as written.

## Non-goals / anti-goals

- No progress text, tool steps or streaming (still out, M11bh plan). The typing sign carries no words.
- A typing sign must never delay or drop a real post, even under Telegram's "too fast".
- fuxx's own lines (titles, errors, steps, tasks, labels) never turn into formatting by accident.

## Approaches

- **Telegram HTML (picked).** Render the agent's markdown with fuxx's own reader (`fuxx-text` `markdown::parse`) to
  Telegram's HTML subset, `parse_mode: HTML`. Only `<`, `>`, `&` need escaping; tests read plainly.
- MarkdownV2: about 18 characters must be escaped everywhere; one miss and Telegram refuses the message.
- Entities (offsets in UTF-16 beside plain text): exact but more code, same look.

## Design

**Typing.** The core keeps, per remote tab with an open topic, whether it is working (`observe`: status `Working` and no
ask waiting). `Remote::typing(now)` gives `Out::Typing { topic }` for each working tab whose last sign is 4 s old or
more. The app calls it once a second while paired; the Telegram adapter sends `sendChatAction` `typing` with the
topic's `message_thread_id`. A typing call runs once: never retried, any error only logged, and dropped from a send
batch that already holds a post for the same topic. The sign ends by itself (Telegram clears it after ~5 s, or when the
bot posts).

**Text is markdown.** Every `Out` text is markdown. The agent's words (final output, question parts, a plan's
preview) pass as written; every value fuxx puts into its own lines goes through `md::plain`, which `\`-escapes
markdown punctuation, so it shows exactly as written.

**Telegram renders it.** `telegram/html.rs` turns markdown into Telegram HTML: `<b>`, `<i>`, `<code>`,
`<pre><code class="language-x">`, `<a href>`, `<blockquote>`; headings bold; bullets `•`, numbers kept; a table and a
rule as a `<pre>` block / a line. Length is fitted before tags are closed (text over the limit is cut at a block or
character, never inside a tag, and ends with `…`). Sent, edited and captioned with `parse_mode: HTML`. If Telegram
refuses the formatting (400 "can't parse entities"), the same message goes once as plain text rendered from the same
blocks.

**Discord (M11bi).** The roadmap line and the Flying fuxx design note that M11bi sends the same typing sign (Discord's
typing call) and passes markdown as written.

## Left to the builder

Module names; whether the 1 s tick is a GPUI timer or lives in the link; exact HTML of nested lists and task items.
