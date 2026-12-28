  // What fuxx draws over a page and hears for it (after names.js and context.js; once per page): one closed shadow root
  // that holds the picker (overlay.js), the comments' markers (markers.js) and their card (card.js), and is there only
  // while one of them is. guard.js hands it what a person does; it says what came of it.
  const guard = globalThis.fuxxGuard;
  guard.install();
  const CLICK = 4;
  const GAP = 8;
  const EVERY = 200;
  let look = null;

  const wellFormed = (s) => typeof s.toWellFormed === 'function' ? s.toWellFormed()
    : s.replace(/[\uD800-\uDBFF][\uDC00-\uDFFF]|[\uD800-\uDFFF]/g, (c) => c.length === 2 ? c : '\uFFFD');
  const say = (kind, more) => webkit.messageHandlers.fuxx.postMessage(
    JSON.stringify({ kind, ...more }, (_, v) => typeof v === 'string' ? wellFormed(v) : v));

  // Not a name of its own: a page can define any element with one, and would be handed this root with it.
  const host = document.createElement('div');
  host.setAttribute('data-fuxx-layer', '');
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
    .bar, .card { position: fixed; border-radius: 8px; pointer-events: auto; background: rgb(var(--panel));
      border: 1px solid rgb(var(--border)); box-shadow: 0 4px 16px rgba(0, 0, 0, .28); }
    .bar { display: flex; gap: 4px; padding: 4px; }
    .button { padding: 6px 10px; border-radius: 5px; white-space: nowrap; color: rgb(var(--text)); }
    .button.over { background: rgb(var(--hover)); }
    .button.main { background: rgb(var(--accent)); color: rgb(var(--on-accent)); }
    .button.main.over { filter: brightness(1.08); }
    .button.close { padding: 6px 8px; color: rgb(var(--dim)); }
    .button.off { opacity: .45; }
    .button.at { outline: 2px solid rgb(var(--accent)); outline-offset: 1px; }
    .marker { position: fixed; box-sizing: border-box; min-width: 20px; height: 20px; padding: 0 5px; line-height: 17px;
      border: 1.5px solid rgb(var(--panel)); border-radius: 10px; pointer-events: auto; text-align: center;
      font-size: 11px; font-weight: 600; background: rgb(var(--accent)); color: rgb(var(--on-accent));
      box-shadow: 0 1px 4px rgba(0, 0, 0, .35); }
    .marker.over, .marker.on { filter: brightness(1.12); }
    .card { box-sizing: border-box; width: 320px; max-width: calc(100vw - 16px); padding: 8px; display: flex;
      flex-direction: column; gap: 8px; color: rgb(var(--text)); }
    .intents, .row { display: flex; flex-wrap: wrap; gap: 4px; }
    .row { justify-content: flex-end; }
    .intent { padding: 5px 8px; color: rgb(var(--dim)); }
    .intent.on { background: rgb(var(--hover)); color: rgb(var(--text)); }
    .words { all: unset; display: block; box-sizing: border-box; width: 100%; height: 66px; padding: 7px 8px; overflow-y: auto;
      border: 1px solid rgb(var(--border)); border-radius: 6px; font: 400 13px/18px -apple-system, system-ui, sans-serif;
      color: rgb(var(--text)); caret-color: rgb(var(--accent)); white-space: pre-wrap; overflow-wrap: break-word;
      -webkit-user-select: text; user-select: text; cursor: text; }
    .words:focus { border-color: rgb(var(--accent)); }
    .words::placeholder { color: rgb(var(--dim)); }
    .to { display: flex; justify-content: space-between; gap: 8px; border: 1px solid rgb(var(--border)); }
    .to::after { content: '▾'; color: rgb(var(--dim)); }
    .name { overflow: hidden; text-overflow: ellipsis; line-height: 15px; margin: -1.5px 0; }
    .list { display: flex; flex-direction: column; max-height: 140px; overflow-y: auto; border-radius: 6px;
      border: 1px solid rgb(var(--border)); }
    .list .button { flex: none; overflow: hidden; text-overflow: ellipsis; line-height: 15px; }
    .list .button.on { color: rgb(var(--accent)); }
    .says { line-height: 15px; }
    .delete { margin-right: auto; color: rgb(var(--dim)); }`;
  // A sheet of the script's own isn't the page's inline style, which its Content-Security-Policy may forbid.
  try {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(CSS_TEXT);
    root.adoptedStyleSheets = [sheet];
  } catch (_) {
    root.append(Object.assign(document.createElement('style'), { textContent: CSS_TEXT }));
  }
  const make = (name, parent, kind = 'div') => {
    const e = document.createElement(kind);
    e.className = name;
    parent.append(e);
    return e;
  };
  const all = make('all', root);
  const buttons = new Map();
  const button = (parent, name, words, does) => {
    const e = make('button ' + name, parent);
    e.setAttribute('role', 'button');
    e.textContent = words;
    buttons.set(e, does);
    return e;
  };
  const drop = (e) => { buttons.delete(e); e.remove(); };
  const press = (e) => { if (buttons.has(e) && !e.classList.contains('off')) buttons.get(e)(); };

  // The element at a place, and the one with the focus, inside whatever open shadow roots they are.
  const deepAt = (x, y) => {
    let e = document.elementFromPoint(x, y);
    while (e && e.shadowRoot) {
      const inner = e.shadowRoot.elementFromPoint(x, y);
      if (!inner || inner === e) break;
      e = inner;
    }
    return e;
  };
  const deepFocus = () => {
    let e = document.activeElement;
    while (e && e.shadowRoot && e.shadowRoot.activeElement) e = e.shadowRoot.activeElement;
    return e;
  };
  const isModal = (e) => { try { return e.matches(':modal'); } catch (_) { return false; } };
  const modalRound = (from) => {
    let e = from;
    while (e && !isModal(e)) e = e.assignedSlot || e.parentElement || e.getRootNode().host;
    return e || null;
  };
  // Where the page still takes the mouse: in the open modal dialog the mouse is over (its backdrop is all the rest),
  // else the one with the focus, else the one it was in, else the last; without one, anywhere.
  const home = () => {
    const over = mouse && deepAt(mouse.clientX, mouse.clientY);
    const was = host.parentNode;
    const last = () => {
      try { return Array.from(document.querySelectorAll(':modal')).pop(); } catch (_) { return null; }
    };
    return (over && over !== host && modalRound(over)) || modalRound(deepFocus())
      || (was && was.isConnected && isModal(was) ? was : null) || last() || document.documentElement;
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

  const put = (e, r) => {
    e.style.left = r.x + 'px';
    e.style.top = r.y + 'px';
    e.style.width = r.width + 'px';
    e.style.height = r.height + 'px';
  };
  const offScreen = (r) => !r || r.y + r.height < 0 || r.y > innerHeight || r.x + r.width < 0 || r.x > innerWidth;
  // `e` below `r`, else above it, else inside its lower edge.
  const beside = (e, r) => {
    const { width, height } = e.getBoundingClientRect();
    let y = r.y + r.height + GAP;
    if (y + height > innerHeight) y = r.y - GAP - height - (r.y < 22 ? 0 : 20);
    if (y < 0) y = Math.max(GAP, innerHeight - GAP - height);
    e.style.left = Math.max(GAP, Math.min(r.x, innerWidth - width - GAP)) + 'px';
    e.style.top = y + 'px';
  };

  // What of fuxx's is at an event's place; none: the page's.
  const ourAt = (event) => {
    const e = root.elementFromPoint(event.clientX, event.clientY);
    return e && e !== host && root.contains(e) && !shields.contains(e) && e !== all ? e : null;
  };
  const buttonAt = (event) => {
    const e = ourAt(event);
    const own = e && e.closest('.button, .marker');
    return own && buttons.has(own) ? own : null;
  };

  // The press going on: on something of ours (`ours`, its `button` if it is one), in the card's text, or on the page.
  let pressed = null;
  let mouse = null;
  const down = (event) => {
    if (event.button !== 0 || event.ctrlKey || !event.isPrimary) return;
    // Not left to the timer: a dialog may have just opened, and a page out of sight has a slow one.
    settle();
    const ours = ourAt(event);
    if (ours) pressed = { ours, button: buttonAt(event) };
    else if (!closesCard()) pressed = picker.on ? { from: at(event), box: null } : null;
  };
  const move = (event) => {
    mouse = event;
    const over = buttonAt(event);
    for (const e of buttons.keys()) e.classList.toggle('over', e === over);
    picker.move(event);
  };
  const up = (event) => {
    const was = pressed;
    pressed = null;
    if (!was || event.button !== 0) return;
    if (was.from) picker.up(event, was);
    else if (was.button && was.button === buttonAt(event)) press(was.button);
  };
  const at = (event) => ({ x: Math.max(0, Math.min(event.clientX, innerWidth)),
    y: Math.max(0, Math.min(event.clientY, innerHeight)) });

  // Whether an event is on the layer, and not on something of the page's.
  const onLayer = (event) => event.composedPath().includes(host);
  const MOUSE = /^(pointer|mouse|click|dblclick|auxclick|contextmenu|select|drag|touch|webkitmouse|gotpointer|lostpointer)/;
  const hear = (event) => {
    if (picker.asked) return false;
    let passes = false;
    if (event.type === 'keydown') {
      // The page may have taken the focus since: what the key writes goes to who has it after this.
      if (card && root.activeElement !== words) words.focus({ preventScroll: true });
      passes = card ? cardKey(event) : picker.on && picker.key(event);
    }
    // What typing brings is the card's text box's own, and no field's of the page.
    else if (!MOUSE.test(event.type)) {
      const ours = !!card && onLayer(event);
      if (ours && event.type === 'input') showCard();
      return ours;
    }
    // So is a press in it, wherever it goes.
    else {
      const inWords = pressed ? pressed.ours === words : !!card && ourAt(event) === words;
      switch (event.type) {
        case 'pointerdown': down(event); break;
        case 'pointermove': move(event); break;
        case 'pointerup': up(event); break;
        case 'pointercancel': pressed = null; break;
        default: return inWords || (!!card && ourAt(event) === words);
      }
      passes = inWords || (!!pressed && pressed.ours === words);
    }
    draw();
    return passes;
  };

  const draw = () => {
    if (!awake) return;
    picker.draw();
    drawMarkers();
    drawCard();
  };
  const tick = () => {
    if (picker.asked) return;
    settle();
    picker.tick();
    keepFocus();
    draw();
  };
  const scrolled = () => {
    if (picker.asked) return;
    picker.scrolled();
    draw();
  };
  const left = () => {
    const was = picker.on;
    end();
    if (was) say('stopped');
  };
  // Nothing of it is left.
  const end = () => {
    closeCard(true);
    picker.stop();
    keep([]);
  };

  // Whether it is there, and who hears: after anything of it comes or goes.
  let awake = false;
  let ticking = 0;
  const sync = () => {
    const takes = picker.on || !!card;
    if (takes) guard.on = hear;
    else if (guard.on === hear) {
      // What is left of the press or the key that ended it isn't the page's either.
      const rest = guard.on = () => false;
      setTimeout(() => { if (guard.on === rest) guard.on = null; }, 250);
    }
    guard.host = kept.length ? host : null;
    guard.marked = kept.length ? hear : null;
    const now = takes || kept.length > 0;
    if (now === awake) {
      if (now) tick();
      return;
    }
    awake = now;
    const change = now ? addEventListener : removeEventListener;
    change('scroll', scrolled, { capture: true, passive: true });
    change('resize', scrolled, { capture: true, passive: true });
    change('pagehide', left, true);
    if (now) {
      ticking = setInterval(tick, EVERY);
      tick();
    } else {
      clearInterval(ticking);
      host.remove();
      mouse = pressed = null;
    }
  };

  // fuxx's colours and words, and who can be asked.
  const told = (next) => {
    look = next;
    for (const [name, value] of Object.entries(look.colors)) all.style.setProperty('--' + name, value);
    askButton.textContent = look.ask;
    if (card) showCard();
  };
  // A picture of the page has nothing of this in it. Seen through, not gone: the text box keeps the keyboard.
  let hiding = 0;
  const hide = (hides) => {
    hiding = Math.max(0, hiding + (hides ? 1 : -1));
    host.style.setProperty('opacity', hiding ? '0' : '1', 'important');
  };
