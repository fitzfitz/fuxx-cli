  // The page kept for an agent that works in it (after cursor.js): what the person does goes to guard.js' `lock` and not to the
  // page, until they take it over in fuxx. While the agent works between its steps the page is dimmed, its
  // cursor steps back, and a pill with its mark is in the middle. Nothing of it is in a picture (`hide`).
  // Not one sheet over the page to catch the clicks: the wheel would scroll nothing under it. Only what has a document of its
  // own, where guard.js hears nothing, has a shield, and doesn't keep the keyboard.
  const FRAMES = 'iframe, frame, object, embed';
  const EVERY = 250;
  const SAID = 1800;
  let held = null;
  const heldParts = () => {
    const { host, root } = closedRoot('data-fuxx-hold', MARK_CSS + `
      .dim { position: fixed; inset: 0; background: #0b0b12; opacity: 0; transition: opacity .2s; }
      .middle { position: fixed; inset: 0; display: grid; place-items: center; opacity: 0; transform: scale(.97);
        transition: opacity .2s, transform .2s; }
      .works .dim { opacity: .25; transition: opacity .25s .4s; }
      .works .middle { opacity: 1; transform: none; transition: opacity .2s .4s, transform .2s .4s; }
      .still .dim, .still .middle { transform: none; transition-duration: 0s; }
      .pill { display: flex; gap: 10px; align-items: center; max-width: calc(100vw - 32px); box-sizing: border-box;
        padding: 6px 16px 6px 6px; border-radius: 22px; background: #1b1b22; color: #f1f1f5;
        box-shadow: 0 0 0 1px rgba(255, 255, 255, .16), 0 8px 28px rgba(0, 0, 0, .45);
        font: 500 13px/18px -apple-system, system-ui, sans-serif; }
      .loader { position: relative; flex: none; width: 32px; height: 32px; overflow: hidden; border-radius: 50%;
        background: rgba(255, 255, 255, .22); }
      .light { position: absolute; inset: -8px;
        background: conic-gradient(transparent 30%, rgb(var(--light)) 85%, rgb(var(--light)) 97%, transparent); }
      .works:not(.still) .light { animation: turns 1.1s linear infinite; }
      .few.works:not(.still) .light { animation-timing-function: steps(14); }
      @keyframes turns { to { transform: rotate(1turn); } }
      .ground { position: absolute; inset: 2.5px; display: grid; place-items: center; border-radius: 50%;
        background: #1b1b22; }
      .says { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
      .shield { position: fixed; pointer-events: auto; cursor: not-allowed; }`);
    const all = part('all', root);
    const shields = part('shields', all);
    part('dim', all);
    const pill = part('pill', part('middle', all));
    const loader = part('loader', pill);
    part('light', loader);
    return { host, all, shields, ground: part('ground', loader), says: part('says', pill), words: '', locked: '', told: 0,
      ticking: 0, hiding: 0 };
  };
  // The keys would go to the document of a frame that has the focus: it loses that. By way of fuxx's own element: WebKit
  // does nothing when a frame is told to `blur`.
  const unfocus = () => {
    let at = document.activeElement;
    while (at && at.shadowRoot && at.shadowRoot.activeElement) at = at.shadowRoot.activeElement;
    if (!at || !at.matches(FRAMES)) return;
    held.host.tabIndex = -1;
    held.host.focus({ preventScroll: true });
    held.host.blur();
  };
  const shield = () => {
    if (!held) return;
    unfocus();
    const boxes = Array.from(document.querySelectorAll(FRAMES), (e) => e.getBoundingClientRect())
      .filter((box) => box.width && box.height);
    const { shields } = held;
    while (shields.childElementCount > boxes.length) shields.lastChild.remove();
    while (shields.childElementCount < boxes.length) part('shield', shields);
    boxes.forEach((box, i) => {
      for (const side of ['left', 'top', 'width', 'height']) shields.children[i].style[side] = box[side] + 'px';
    });
  };
  const says = () => {
    if (held) held.says.textContent = performance.now() - held.told < SAID ? held.locked : held.words;
  };
  // What the person did: a press or a key is told, so that fuxx shows the way out. Copying what is selected is no harm, and
  // fuxx's own ⌘ keys are its to hear.
  const EDITS = ['x', 'v', 'z', 'y', 'Backspace', 'Delete', 'Enter'];
  const ONLY_HELD = ['Meta', 'Control', 'Alt', 'Shift', 'CapsLock', 'Fn'];
  const lock = (event) => {
    const key = event.type === 'keydown' && !ONLY_HELD.includes(event.key);
    const passes = event.type.startsWith('key') && event.metaKey && !EDITS.includes(event.key);
    const now = performance.now();
    if ((event.type === 'pointerdown' || (key && !passes)) && !(now - held.told < SAID)) {
      held.told = now;
      says();
      setTimeout(says, SAID);
      webkit.messageHandlers.fuxx.postMessage(JSON.stringify({ kind: 'locked' }));
    }
    return passes;
  };
  // A page that is left may be come back to as it was, scripts and all, and its agent gone by then: it keeps nothing. One
  // that is still kept is told so again.
  const leaves = () => globalThis.fuxxHold.free();
  const hold = ({ mark, words, locked, works, moves, few, at }) => {
    if (!held) {
      held = heldParts();
      held.told = -SAID;
      held.ticking = setInterval(shield, EVERY);
      for (const type of ['scroll', 'resize']) addEventListener(type, shield, { capture: true, passive: true });
      addEventListener('pagehide', leaves, true);
    }
    // Before the pill, which is over it.
    rests({ mark, moves, at });
    const { host, all, ground } = held;
    if (!host.isConnected) document.documentElement.append(host);
    onTop(host);
    Object.assign(held, { words, locked });
    colored(all, mark);
    ground.replaceChildren(markOf(mark));
    says();
    shield();
    all.classList.toggle('still', !moves);
    all.classList.toggle('few', few);
    // Where it starts from is drawn first, or nothing fades in.
    all.getBoundingClientRect();
    all.classList.toggle('works', works);
    stepsBack(works);
    const guard = globalThis.fuxxGuard;
    if (guard) guard.lock = lock;
    return done;
  };
  // The cursor was brought to the top, by one call of several at once: while the pill is there it goes back behind it.
  const behindPill = () => {
    const pill = held !== null && held.all.classList.contains('works');
    if (pill) onTop(held.host);
    stepsBack(pill);
  };
  // The person's, its agent's cursor still on it.
  const rest = (how) => {
    globalThis.fuxxHold.free();
    rests(how);
    return done;
  };
  globalThis.fuxxHold = {
    free() {
      if (!held) return;
      clearInterval(held.ticking);
      for (const type of ['scroll', 'resize']) removeEventListener(type, shield, { capture: true });
      removeEventListener('pagehide', leaves, true);
      held.host.remove();
      held = null;
      if (globalThis.fuxxGuard) globalThis.fuxxGuard.lock = null;
      stepsBack(false);
    },
    hide(hides) {
      if (!held) return;
      held.hiding = Math.max(0, held.hiding + (hides ? 1 : -1));
      held.host.style.setProperty('opacity', held.hiding ? '0' : '1', 'important');
    },
  };
