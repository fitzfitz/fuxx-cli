  // An agent's cursor (after root.js): it glides to what the agent touches next, outlines it, and says why, in the agent's
  // words. It takes no click, and is in no picture (`hide`, which `pick::hide_js` calls).
  // Starts after page.js and acts.js.
  const GLIDE = 180;
  const OUTLINE = 1000;
  const STAYS = 30000;
  const FADE = 200;
  let cursor = null;
  const cursorParts = () => {
    const { host, root } = closedRoot('data-fuxx-cursor', `
      .ring { position: fixed; box-sizing: border-box; border: 2px solid rgb(var(--agent)); border-radius: 9px;
        box-shadow: 0 0 0 4px rgba(var(--agent), .2); }
      .cursor { position: fixed; left: 0; top: 0; width: 20px; height: 22px; filter: drop-shadow(0 2px 4px rgba(0, 0, 0, .35)); }
      .arrow { position: absolute; inset: 0; background: rgb(var(--agent));
        clip-path: polygon(10% 7%, 88% 50%, 54% 56%, 37% 86%); }
      .edge { position: absolute; inset: -1.5px; background: #fff; clip-path: polygon(6% 1%, 99% 50%, 59% 61%, 37% 99%); }
      .why { position: absolute; left: 17px; top: 19px; box-sizing: border-box; max-width: calc(100vw - 16px); overflow: hidden;
        text-overflow: ellipsis; white-space: nowrap; padding: 6px 9px; border-radius: 3px 9px 9px 9px; color: #fff;
        background: rgb(var(--agent)); font: 600 11px/13px -apple-system, system-ui, sans-serif; }
      .why:empty { display: none; }`);
    const part = (name, parent) => {
      const e = document.createElement('div');
      e.className = name;
      parent.append(e);
      return e;
    };
    const arrow = part('cursor', root);
    part('edge', arrow);
    part('arrow', arrow);
    for (const type of ['scroll', 'resize']) addEventListener(type, follow, { capture: true, passive: true });
    return { host, root, part, arrow, why: part('why', arrow), el: null, at: null, ring: null, ends: [], hiding: 0 };
  };
  const cursorGone = () => {
    if (!cursor) return;
    for (const type of ['scroll', 'resize']) removeEventListener(type, follow, { capture: true });
    for (const end of cursor.ends) end.cancel();
    cursor.host.remove();
    cursor = null;
  };
  // `e` is gone `after` that many milliseconds, by the page's own drawing: its timers may be held back.
  const fades = (e, after, then) => {
    const end = e.animate([{ opacity: 1 }, { opacity: 0 }], { delay: after, duration: FADE, fill: 'forwards' });
    end.onfinish = then;
    return end;
  };
  // Its outline round its element, and the arrow on the middle of it; where that is.
  const placeCursor = () => {
    const { el, ring, arrow, why } = cursor;
    const box = el.getBoundingClientRect();
    for (const [side, value] of [['left', box.left - 5], ['top', box.top - 5], ['width', box.width + 10], ['height', box.height + 10]]) {
      ring.style[side] = value + 'px';
    }
    const { clientX: x, clientY: y } = middle(el);
    // The words stay in the window: left of the arrow, or over it, where there is no room.
    const { width, height } = why.getBoundingClientRect();
    why.style.left = Math.max(8 - x, Math.min(17, innerWidth - 8 - width - x)) + 'px';
    why.style.top = (y + 19 + height > innerHeight - 8 ? -height - 4 : 19) + 'px';
    cursor.at = arrow.style.transform = `translate(${x}px, ${y}px)`;
    return cursor.at;
  };
  // The page moved under it. An element that is gone leaves it where it was.
  const follow = () => { if (cursor && cursor.el && cursor.el.isConnected) placeCursor(); };
  // To the element of `ref` (none: the one with the page's focus). `stays`: its outline does as long as the cursor.
  // Answers {ok, glides}: whether it is on its way there now.
  const point = ({ ref, agent, why, moves, stays }) => {
    const el = ref === null ? document.activeElement : elementOf(ref);
    if (ref !== null && !el) return { error: 'unknown ref ' + ref };
    if (!el || el === document.body || el === document.documentElement) return done;
    if (ref !== null) inView(el);
    const box = el.getBoundingClientRect();
    if (!box.width || !box.height) return done;
    cursor = cursor || cursorParts();
    const { host, arrow, part, root } = cursor;
    if (!host.isConnected) document.documentElement.append(host);
    onTop(host);
    for (const end of cursor.ends) { end.onfinish = null; end.cancel(); }
    if (cursor.ring) cursor.ring.remove();
    arrow.style.setProperty('--agent', agent);
    cursor.why.textContent = why;
    const ring = cursor.ring = part('ring', root);
    ring.style.setProperty('--agent', agent);
    arrow.before(ring);
    const from = cursor.at;
    cursor.el = el;
    const to = placeCursor();
    const glides = moves && !document.hidden && from !== null && from !== to;
    if (glides) arrow.animate([{ transform: from }, { transform: to }], { duration: GLIDE, easing: 'cubic-bezier(.2, .7, .2, 1)' });
    cursor.ends = [fades(ring, stays ? STAYS : OUTLINE, () => ring.remove()), fades(arrow, STAYS, cursorGone)];
    return { ok: true, glides };
  };
  globalThis.fuxxCursor = {
    // The mouse goes along: a menu it held open closes.
    gone() { cursorGone(); over(null); },
    // Seen through, not gone.
    hide(hides) {
      if (!cursor) return;
      cursor.hiding = Math.max(0, cursor.hiding + (hides ? 1 : -1));
      cursor.host.style.setProperty('opacity', cursor.hiding ? '0' : '1', 'important');
    },
  };
