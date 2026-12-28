  // Picking (after names.js and context.js; `look` is the caller's): the outline under the mouse, the box being drawn,
  // the pick and its buttons, in a closed shadow root. guard.js hands it what a person does; it says what came of it.
  const guard = globalThis.fuxxGuard;
  if (globalThis.fuxxPick) globalThis.fuxxPick.stop();
  guard.install();
  const MARK = 'data-fuxx-pick';
  const CLICK = 4;
  const GAP = 8;
  const EVERY = 200;
  const SCROLLS = ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'PageUp', 'PageDown', 'Home', 'End', ' '];

  const wellFormed = (s) => typeof s.toWellFormed === 'function' ? s.toWellFormed()
    : s.replace(/[\uD800-\uDBFF][\uDC00-\uDFFF]|[\uD800-\uDFFF]/g, (c) => c.length === 2 ? c : '\uFFFD');
  const say = (kind, more) => webkit.messageHandlers.fuxx.postMessage(
    JSON.stringify({ kind, ...more }, (_, v) => typeof v === 'string' ? wellFormed(v) : v));

  const host = document.createElement('fuxx-pick');
  // Set on the element itself and important: no style of the page's gets past them.
  for (const [name, value] of Object.entries({ all: 'initial', position: 'fixed', inset: '0', width: '100%',
    height: '100%', display: 'block', overflow: 'visible', 'pointer-events': 'none', 'z-index': '2147483647' })) {
    host.style.setProperty(name, value, 'important');
  }
  const root = host.attachShadow({ mode: 'closed' });
  const CSS_TEXT = `
    .all { position: absolute; inset: 0; pointer-events: none; font: 500 12px/1 -apple-system, system-ui, sans-serif;
      -webkit-user-select: none; user-select: none; cursor: default; }
    .all [hidden] { display: none !important; }
    .shield { position: fixed; pointer-events: auto; }
    .frame { position: fixed; box-sizing: border-box; border: 1.5px solid rgb(var(--accent)); border-radius: 3px;
      background: rgba(var(--accent), .10); }
    .frame.picked { border-width: 2px; background: rgba(var(--accent), .06); }
    .frame.box { border-style: dashed; }
    .size { position: absolute; left: -1.5px; bottom: calc(100% + 4px); padding: 3px 6px; border-radius: 4px;
      white-space: nowrap; background: rgb(var(--accent)); color: rgb(var(--on-accent)); font-size: 11px; }
    .size.in { bottom: auto; top: 4px; left: 4px; }
    .bar { position: fixed; display: flex; gap: 4px; padding: 4px; border-radius: 8px; pointer-events: auto;
      background: rgb(var(--panel)); border: 1px solid rgb(var(--border)); box-shadow: 0 4px 16px rgba(0, 0, 0, .28); }
    .button { padding: 6px 10px; border-radius: 5px; white-space: nowrap; color: rgb(var(--text)); }
    .button.over { background: rgb(var(--hover)); }
    .button.main { background: rgb(var(--accent)); color: rgb(var(--on-accent)); }
    .button.main.over { filter: brightness(1.08); }
    .button.close { padding: 6px 8px; color: rgb(var(--dim)); }`;
  // A sheet of the script's own isn't the page's inline style, which its Content-Security-Policy may forbid.
  try {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(CSS_TEXT);
    root.adoptedStyleSheets = [sheet];
  } catch (_) {
    root.append(Object.assign(document.createElement('style'), { textContent: CSS_TEXT }));
  }
  const make = (name, parent) => {
    const e = document.createElement('div');
    e.className = name;
    parent.append(e);
    return e;
  };
  const all = make('all', root);
  for (const [name, value] of Object.entries(look.colors)) all.style.setProperty('--' + name, value);
  const shields = make('shields', all);
  const frame = (name) => {
    const e = make('frame ' + name, all);
    e.hidden = true;
    return { e, size: make('size', e) };
  };
  const over = frame('over');
  const chosen = frame('picked');
  const drawn = frame('box');
  const bar = make('bar', all);
  bar.hidden = true;
  const buttons = new Map();
  const button = (name, words, does) => {
    const e = make('button ' + name, bar);
    e.setAttribute('role', 'button');
    e.textContent = words;
    buttons.set(e, does);
    return e;
  };

  // `el`: an element; or `box`, from the page's top left, and the elements `inside` it.
  let pick = null;
  let hovered = null;
  let press = null;
  let mouse = null;

  // Where the page still takes the mouse: in the open modal dialog that has the focus (or the last), else anywhere.
  const home = () => {
    let modals = [];
    try { modals = Array.from(document.querySelectorAll(':modal')); } catch (_) {}
    return modals.find((m) => m.contains(document.activeElement)) || modals.pop() || document.documentElement;
  };
  const settle = () => {
    const to = home();
    if (host.parentNode === to) return;
    to.append(host);
    // Above whatever the page has in the top layer.
    if (typeof host.showPopover === 'function') {
      host.setAttribute('popover', 'manual');
      try { host.showPopover(); } catch (_) {}
    }
  };

  // What the mouse does over a frame or a disabled control isn't told to this page: a shield over each is.
  const shielded = new Map();
  const SHIELDED = 'iframe, frame, embed, object, button:disabled, input:disabled, select:disabled, textarea:disabled';
  const shield = () => {
    const now = new Set(document.querySelectorAll(SHIELDED));
    for (const [el, e] of shielded) if (!now.has(el)) { e.remove(); shielded.delete(el); }
    for (const el of now) {
      const r = rectOf(el);
      let e = shielded.get(el);
      if (!e) shielded.set(el, e = make('shield', shields));
      put(e, r);
    }
  };
  const put = (e, r) => {
    e.style.left = r.x + 'px';
    e.style.top = r.y + 'px';
    e.style.width = r.width + 'px';
    e.style.height = r.height + 'px';
  };

  // The page's element at a place; none on the bar.
  const under = (x, y) => {
    let el = document.elementFromPoint(x, y);
    if (el === host) {
      // A shield lies over whatever covers its frame too, so it is asked without them.
      shields.hidden = true;
      el = document.elementFromPoint(x, y);
      shields.hidden = false;
    }
    return el === host ? null : el;
  };
  const buttonAt = (event) => {
    const e = root.elementFromPoint(event.clientX, event.clientY);
    return buttons.has(e) && !bar.hidden ? e : null;
  };
  const onBar = (event) => !bar.hidden && bar.contains(root.elementFromPoint(event.clientX, event.clientY));

  const rectOfPick = () => pick.el ? rectOf(pick.el)
    : { ...pick.box, x: pick.box.x - scrollX, y: pick.box.y - scrollY };

  // Where the pick is in your code, once found.
  let where = '';
  const show = (f, r, words, more) => {
    f.e.hidden = !r;
    if (!r) return;
    put(f.e, r);
    f.size.textContent = `${words} ${Math.round(r.width)}×${Math.round(r.height)}`.trim() + (more ? ' · ' + more : '');
    f.size.classList.toggle('in', r.y < 22);
  };
  // Below the pick, else above it, else inside its lower edge.
  const placeBar = (r) => {
    const off = !r || r.y + r.height < 0 || r.y > innerHeight || r.x + r.width < 0 || r.x > innerWidth;
    bar.hidden = off;
    if (off) return;
    const { width, height } = bar.getBoundingClientRect();
    let y = r.y + r.height + GAP;
    if (y + height > innerHeight) y = r.y - GAP - height - (r.y < 22 ? 0 : 20);
    if (y < 0) y = innerHeight - GAP - height;
    bar.style.left = Math.max(GAP, Math.min(r.x, innerWidth - width - GAP)) + 'px';
    bar.style.top = y + 'px';
  };
  const draw = () => {
    if (pick && pick.el && !pick.el.isConnected) clear();
    if (hovered && !hovered.isConnected) hovered = null;
    const same = pick && pick.el === hovered;
    show(over, !press && hovered && !same ? rectOf(hovered) : null, hovered ? hovered.localName : '');
    show(chosen, pick && !(press && press.box) ? rectOfPick() : null, pick && pick.el ? pick.el.localName : '', where);
    show(drawn, press && press.box, '');
    placeBar(pick && !(press && press.from) ? rectOfPick() : null);
  };

  const unmark = () => {
    for (const el of document.querySelectorAll(`[${MARK}]`)) el.removeAttribute(MARK);
  };
  const about = () => {
    const page = { url: location.href.slice(0, 8000), title: clip(document.title, 200),
      window: [innerWidth, innerHeight] };
    if (pick.el) return { ...page, element: describe(pick.el) };
    return { ...page, area: { rect: rectOfPick(), inside: pick.inside.map(describe) } };
  };
  const choose = (next) => {
    unmark();
    where = '';
    pick = next;
    // By these its source is found, in the page's own world.
    (pick.el ? [pick.el] : pick.inside).forEach((el, i) => el.setAttribute(MARK, String(i + 1)));
    say('selected', { pick: about() });
  };
  const clear = () => {
    if (!pick) return;
    unmark();
    pick = null;
    say('cleared');
  };
  // Asked: nothing of it shows any more (the picture comes next), and it takes nothing more; whoever hears ends it.
  let asked = false;
  const ask = () => {
    if (!pick) return;
    const told = about();
    asked = true;
    host.style.setProperty('display', 'none', 'important');
    say('ask', { pick: told });
  };

  const boxOf = (a, b) => ({ x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), width: Math.abs(a.x - b.x),
    height: Math.abs(a.y - b.y) });
  const at = (event) => ({ x: Math.max(0, Math.min(event.clientX, innerWidth)),
    y: Math.max(0, Math.min(event.clientY, innerHeight)) });
  const aim = (event) => {
    if (onBar(event)) return null;
    const el = under(event.clientX, event.clientY);
    return event.altKey && el && el.parentElement ? el.parentElement : el;
  };

  const down = (event) => {
    if (event.button !== 0 || event.ctrlKey || !event.isPrimary) return;
    const pressed = buttonAt(event);
    if (pressed || onBar(event)) press = { button: pressed };
    else press = { from: at(event), box: null };
  };
  const move = (event) => {
    mouse = event;
    for (const e of buttons.keys()) e.classList.toggle('over', e === buttonAt(event));
    if (press && press.from) {
      const to = at(event);
      if (press.box || Math.hypot(to.x - press.from.x, to.y - press.from.y) >= CLICK) press.box = boxOf(press.from, to);
    }
    hovered = press ? null : aim(event);
  };
  const up = (event) => {
    const was = press;
    press = null;
    if (!was || event.button !== 0) return;
    if (!was.from) {
      if (was.button && was.button === buttonAt(event)) buttons.get(was.button)();
      return;
    }
    if (was.box) {
      const box = was.box;
      // Only in the dialog, when one is open: the rest can't be used.
      const from = host.parentNode === document.documentElement ? document.body : host.parentNode;
      const middle = under(box.x + box.width / 2, box.y + box.height / 2);
      const inside = from ? within(box, from, middle).filter((el) => el !== host) : [];
      choose({ box: { ...box, x: box.x + scrollX, y: box.y + scrollY }, inside });
      return;
    }
    const el = aim(event);
    if (el) choose({ el });
  };
  const key = (event) => {
    if (event.key === 'Escape') {
      if (press) press = null;
      else if (pick) clear();
      else { stop(); say('stopped'); }
      return false;
    }
    if (event.metaKey && event.key === 'Enter') {
      ask();
      return false;
    }
    // fuxx's and macOS's own shortcuts; what the page would do with one it never hears of.
    if (event.metaKey) return true;
    const a = document.activeElement;
    return SCROLLS.includes(event.key) && !(a && (isField(a) || a.localName === 'button'));
  };
  const hear = (event) => {
    if (asked) return false;
    let passes = false;
    switch (event.type) {
      case 'pointerdown': down(event); break;
      case 'pointermove': move(event); break;
      case 'pointerup': up(event); break;
      case 'pointercancel': press = null; break;
      case 'keydown': passes = key(event); break;
      default: return false;
    }
    if (globalThis.fuxxPick === me) draw();
    return passes;
  };

  const tick = () => {
    if (asked) return;
    settle();
    shield();
    draw();
  };
  const scrolled = () => {
    if (asked) return;
    if (mouse && !press) hovered = aim(mouse);
    shield();
    draw();
  };
  const left = () => { stop(); say('stopped'); };
  const stop = () => {
    clearInterval(ticking);
    removeEventListener('scroll', scrolled, true);
    removeEventListener('resize', scrolled, true);
    removeEventListener('pagehide', left, true);
    unmark();
    host.remove();
    delete globalThis.fuxxPick;
    // What is left of the press or the key that ended it isn't the page's either.
    const rest = guard.on = () => false;
    setTimeout(() => { if (guard.on === rest) guard.on = null; }, 250);
  };
  const me = {
    stop,
    // The Ask button's words.
    words(words) { askButton.textContent = words; draw(); },
    where(found) { where = found; draw(); },
  };

  const askButton = button('main', look.ask, ask);
  button('comment', 'Comment', () => { if (pick) say('comment', { pick: about() }); });
  button('close', '×', clear);
  globalThis.fuxxPick = me;
  guard.on = hear;
  addEventListener('scroll', scrolled, { capture: true, passive: true });
  addEventListener('resize', scrolled, { capture: true, passive: true });
  addEventListener('pagehide', left, true);
  const ticking = setInterval(tick, EVERY);
  tick();
