  // An agent's cursor (after root.js and mark.js): a drop with its mark, whose corner is the tip. It glides to what the agent
  // touches next, outlines it, says why in the agent's words until they were read, and sends a wave out as it clicks. It
  // takes no click, and is in no picture (`hide`, which `pick::hide_js` calls).
  // Starts after page.js and acts.js.
  const GLIDE = 180;
  const OUTLINE = 1000;
  const STAYS = 30000;
  const FADE = 200;
  const EASE = 'cubic-bezier(.2, .7, .2, 1)';
  // Where the words are from the tip: beside the drop, or under it.
  const BESIDE = { x: 34, y: 1 };
  const UNDER = 36;
  const EDGE = 8;
  let cursor = null;
  const cursorParts = () => {
    const { host, root } = closedRoot('data-fuxx-cursor', MARK_CSS + `
      .ring { position: fixed; box-sizing: border-box; border-radius: 10px; background: rgba(var(--agent), .16);
        box-shadow: 0 0 0 1.5px rgba(var(--agent), .75), 0 0 0 2.5px rgba(255, 255, 255, .35); }
      .cursor { position: fixed; left: 0; top: 0; }
      .body { transition: opacity .2s; }
      .body.back { opacity: .35; transition: opacity .25s .4s; }
      .cursor.still .body { transition-duration: 0s; }
      .drop { position: absolute; left: 0; top: 0; width: 28px; height: 28px; display: grid; place-items: center;
        border-radius: 3px 50% 50% 50%; background: #1b1b22;
        box-shadow: 0 0 0 2px #fff, 0 3px 8px 2px rgba(0, 0, 0, .35); }
      .wave { position: absolute; left: -16px; top: -16px; box-sizing: border-box; width: 32px; height: 32px;
        border-radius: 50%; opacity: 0; border: 2px solid rgb(var(--agent)); box-shadow: 0 0 0 1px rgba(255, 255, 255, .5); }
      .why { position: absolute; box-sizing: border-box; width: max-content; max-width: min(240px, calc(100vw - 16px));
        padding: 5px 10px; border-radius: 9px; background: #1b1b22; color: #f1f1f5;
        box-shadow: 0 0 0 1px rgba(255, 255, 255, .16), 0 4px 14px rgba(0, 0, 0, .32);
        font: 500 12px/16px -apple-system, system-ui, sans-serif; }
      .words { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; overflow: hidden;
        overflow-wrap: anywhere; }`);
    const arrow = part('cursor', root);
    const body = part('body', arrow);
    const wave = part('wave', body);
    const drop = part('drop', body);
    const why = part('why', body);
    const words = part('words', why);
    for (const type of ['scroll', 'resize']) addEventListener(type, follow, { capture: true, passive: true });
    return { host, root, arrow, body, wave, drop, why, words, el: null, at: null, ring: null, ends: [], hiding: 0 };
  };
  const cursorGone = () => {
    if (!cursor) return;
    for (const type of ['scroll', 'resize']) removeEventListener(type, follow, { capture: true });
    for (const end of cursor.ends) end.cancel();
    cursor.host.remove();
    cursor = null;
  };
  // `e` is gone `after` that many milliseconds, by the page's own drawing: its timers may be held back.
  const fades = (e, after, then, takes = FADE) => {
    const end = e.animate([{ opacity: 1 }, { opacity: 0 }], { delay: after, duration: takes, fill: 'forwards' });
    end.onfinish = then;
    return end;
  };
  // How long its words are there: time to see them, and to read each letter of those in sight.
  const reading = (words) => 1500 + 45 * Math.min(words.length, 111);
  // Its outline round its element, and the tip on the middle of it, on a whole pixel (between two it would be soft); where
  // that is.
  const placeCursor = () => {
    const { el, ring, arrow, why } = cursor;
    const box = el.getBoundingClientRect();
    for (const [side, value] of [['left', box.left - 5], ['top', box.top - 5], ['width', box.width + 10], ['height', box.height + 10]]) {
      ring.style[side] = value + 'px';
    }
    const { clientX, clientY } = middle(el);
    const [x, y] = [Math.round(clientX), Math.round(clientY)];
    // The words stay in the window: beside the drop, or under it; with no room there over the outline, for what the agent
    // touches stays in sight.
    const { width, height } = why.getBoundingClientRect();
    const left = Math.max(EDGE - x, Math.min(BESIDE.x, innerWidth - EDGE - Math.ceil(width) - x));
    let top = left < BESIDE.x ? UNDER : BESIDE.y;
    if (y + top + height > innerHeight - EDGE) {
      const over = Math.floor(box.top) - 10 - Math.ceil(height);
      top = over >= EDGE ? over - y : -Math.ceil(height) - EDGE;
    }
    why.style.left = left + 'px';
    why.style.top = top + 'px';
    cursor.at = arrow.style.transform = `translate(${x}px, ${y}px)`;
    return cursor.at;
  };
  // The page moved under it. An element that is gone leaves it where it was.
  const follow = () => { if (cursor && cursor.el && cursor.el.isConnected) placeCursor(); };
  // While the agent thinks: behind what says so (hold.js).
  const stepsBack = (back) => { if (cursor) cursor.body.classList.toggle('back', back); };
  // To the element of `ref` (none: the one with the page's focus). `stays`: its outline does as long as the cursor;
  // `clicks`: it is about to click there. Answers {ok, glides}: whether it is on its way there now.
  const point = ({ ref, mark, why, moves, stays, clicks }) => {
    const el = ref === null ? document.activeElement : elementOf(ref);
    if (ref !== null && !el) return { error: 'unknown ref ' + ref };
    if (!el || el === document.body || el === document.documentElement) return done;
    if (ref !== null) inView(el);
    const box = el.getBoundingClientRect();
    if (!box.width || !box.height) return done;
    cursor = cursor || cursorParts();
    const { host, arrow, root } = cursor;
    if (!host.isConnected) document.documentElement.append(host);
    onTop(host);
    for (const end of cursor.ends) { end.onfinish = null; end.cancel(); }
    if (cursor.ring) cursor.ring.remove();
    colored(arrow, mark);
    arrow.classList.toggle('still', !moves);
    stepsBack(false);
    cursor.drop.replaceChildren(markOf(mark));
    cursor.words.textContent = why;
    cursor.why.style.display = why ? 'block' : 'none';
    const ring = cursor.ring = part('ring', root);
    colored(ring, mark);
    arrow.before(ring);
    const from = cursor.at;
    cursor.el = el;
    const to = placeCursor();
    const drawn = moves && !document.hidden;
    const glides = drawn && from !== null && from !== to;
    if (glides) arrow.animate([{ transform: from }, { transform: to }], { duration: GLIDE, easing: EASE });
    if (drawn && clicks) {
      const delay = glides ? GLIDE : 0;
      const press = [1, .8, 1].map((scale) => ({ transform: `scale(${scale})` }));
      cursor.drop.animate(press, { delay, duration: 240, easing: 'ease-out' });
      const wave = [{ opacity: .9, transform: 'scale(.2)' }, { opacity: 0, transform: 'scale(1.5)' }];
      cursor.wave.animate(wave, { delay: delay + 60, duration: 460, easing: 'ease-out' });
    }
    cursor.ends = [fades(ring, stays ? STAYS : OUTLINE, () => ring.remove()), fades(arrow, STAYS, cursorGone),
      fades(cursor.why, reading(why), null, moves ? FADE : 0)];
    return { ok: true, glides };
  };
  globalThis.fuxxCursor = {
    // For now: what the mouse holds open stays so.
    leaves() { cursorGone(); },
    // The mouse goes along: a menu it held open closes.
    gone() { cursorGone(); over(null); },
    // Seen through, not gone.
    hide(hides) {
      if (!cursor) return;
      cursor.hiding = Math.max(0, cursor.hiding + (hides ? 1 : -1));
      cursor.host.style.setProperty('opacity', cursor.hiding ? '0' : '1', 'important');
    },
  };
