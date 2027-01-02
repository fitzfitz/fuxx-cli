# The agent's cursor is its mark, and the page is locked while it works: short design

**Status:** approved by the user, 2027-01-02. A chore under note 127
(Browser 3). Mockups: `mockups/browser-agent-cursor.html`, `mockups/browser-agent-thinking.html`.

## Why

The cursor an agent has in the browser tab was "too basic" (the user, 2027-01-02): a flat arrow in the badge's dark colour,
with one line of words that may run across the whole page. It should look made for fuxx, say which agent it is, and have
words that read comfortably. It must be sharp: no pixels, no blur.

## What you see

- **The cursor** is a drop, 28 px, dark (`#1b1b22`) with a 2 px white edge and a shadow. Its top left corner is the tip, on the
  middle of the element. In it is the agent's mark, 16 px. An agent without a mark has its badge's letters there.
- **The words** are on a dark chip beside it: at most 240 px wide and three lines, then "…". The chip has no mark of its own.
- **The chip fades** once there was time to read it: 1.5 s and 45 ms a letter, 6.5 s at most. The drop stays for as long as
  the page is the agent's.
- **Where the chip goes:** right of the drop; under it where the right has no room; over the element's outline where there is
  no room below, so that it never covers what the agent touches.
- **The outline** round the element takes the mark's colour, with a light fill. It still goes after a second.
- **A click** presses the drop in for a moment and sends one wave from its tip. Only for a click, a check and a select.
- **Reduce Motion:** no glide, no press, no wave; the chip goes without a fade.

Unchanged: the cursor takes no click, is in no agent's screenshot, glides for 180 ms, and goes when you take over.

## While the page is the agent's: the cursor, the lock and the loader

Changed on 2027-01-02, after you used it. You: "kalo masih under control agent, cursor selalu muncul dan juga loadernya jika under control agent
dan ada proses (apapun), loadernya muncul". The first version took lock, loader and cursor away for work outside the browser, and a
server an agent had left running counted as that: the cursor was gone right after each click.

- **The agent's** is a page from the agent's first step in it until its turn ends, it goes to another browser tab, or you take over. The
  strip over the page is there for just as long.
- **The cursor** is there all that time, also on a page it has touched nothing in: where it was on the page before, or near the middle.
- **Locked** meanwhile: clicks and keys do nothing. Scrolling still works. The lock stays between two steps.
- **The loader** is there whenever the agent works between two steps, on whatever that is: a command, a file, its answer. After 0.4 s the
  page dims by 25 % and in its middle is a pill with the agent's mark, a light in its colour that runs round it, and "Claude is working…".
  While a step is done the page is bright, so that you see it.
- **The cursor steps back** while the loader is there: under the dimmed layer, at 35 %, with no light of its own.
- **A click on the locked page** lights up Take over in the strip; the pill says "Locked. Take over to use the page" for a moment.
- **The strip** says "Claude is working", and "Claude is using this page" during a step.
- **When it asks you something**, lock and loader go until you answer; the cursor stays.
- **An agent in a terminal** has the same, by its terminal's status (working, waiting, done). Where nothing tells that, the lock ends 10 s after
  its last step and the rest after 30 s. A script in a plain terminal has the cursor only, for 30 s.
- **Reduce Motion:** the loader is there without moving.

What changes for you: today you can type in the page and the agent waits. With the lock you take over first, also while the agent does ten
minutes of other work in the same turn.

Ways that were looked at: the light on the cursor's own edge, three dots, a pulse, a glowing page edge (the user took the
light, moved to a loader in front); for the loader a pill, the mark alone, a card with its own button.

## Sharp at any size

- All of it is vectors, drawn by the page's engine at the screen's own resolution. Only the soft shadow is a blur.
- Antigravity's logo is the one that isn't clean: it holds 11 blur filters, which a page draws as pixels. The cursor gets
  its own drawing of it, the same outline with radial gradients for the blurs. Measured in the mockup at 288 px, its colours
  are 8.5 away from the original's on average, of 441 possible.
- opencode's logo loses its dark square here; the drop is the ground.
- The drop sits on whole pixels.

## Approaches

1. **Fold**, a two-tone arrow: sharp, still an ordinary arrow.
2. **Gloss**, a round arrow with a glow: playful; the glow is a blur, drawn as pixels.
3. **Comet**, a point with a tail: covers the words in the middle of a small button.
4. **Mark**, the agent's logo in a drop. **The user's pick**: it says who without words, so the chip can go.

## How

- `cursor.js` builds the mark from data with `createElementNS`, in its closed root. Not with `innerHTML` (pages with Trusted
  Types refuse it) and not as an image (a page's `img-src` may refuse it).
- `Cursor` (`drive/cursor.rs`) gets the mark's drawing and colour, and whether the act clicks. `MAX_WHY` goes from 80 to 160:
  three lines hold about 115 letters, so today's limit would cut the words before the third line is full.
- The drawings stay with the other logos in `assets/logos/` (`antigravity-flat.svg` is new, with a line in `NOTICE.md`), and
  the app turns them into that data. The logos elsewhere in fuxx don't change.

- The lock and the loader are in the cursor's closed root, over the page, hidden from agents' pictures as the cursor is. The
  agent's own clicks go to the element itself and pass under it; a drag asks the page what is under the pointer, so the lock
  lets it through for that time.
- `Driver` gets the states acting, working and left, still without a clock of its own. What an agent does between its steps is its tab's or its
  terminal's status, as the sidebar shows it: nothing looks at single tool calls. It also keeps where the cursor was, for the next page.
- The light is one turning element, drawn only while it works and the page is shown. On Chromium it turns in 14 steps: each is a picture
  of the whole page there (60 a second before).

## Checks

- Tests: the data of every agent's mark (no filter, no image, none missing); the letters for an unknown agent; the limit of
  160; which acts click; the glide's time in Rust and in the script still the same.
- The cursor's probe in the real browser: three lines and 240 px at most; the chip inside the page in all four corners and not
  over the element at the bottom edge; the chip gone after its time; a page with Trusted Types and a strict `img-src`.
- Tests of `Driver`: each way into and out of working and of the lock, per kind of caller; the 10 s. A scene with a whole workspace: a server that
  goes on running, a click, a file, a question, the end of the turn.
- The probe: a real click and a key on the locked page reach nothing; the agent's click, fill and drag still do; scrolling works;
  Take over frees the page at once; neither lock nor loader is in an agent's picture.
- By the user, on the screen: the movement and the sharpness, on a 1x and a 2x screen.

## Not in it

Other logos in fuxx, the strip over the page, the glide's speed, settings for any of this.
