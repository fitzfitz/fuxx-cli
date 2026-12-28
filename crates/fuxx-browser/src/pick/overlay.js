  // Picking (on stage.js): the outline under the mouse, the box being drawn, the pick and its buttons.
  const MARK = 'data-fuxx-pick';
  const SCROLLS = ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'PageUp', 'PageDown', 'Home', 'End', ' '];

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

  // `el`: an element; or `box`, from the page's top left, and the elements `inside` it.
  let pick = null;
  let hovered = null;

  // What the mouse does over a frame or a disabled control isn't told to this page: a shield over each is.
  const shielded = new Map();
  const SHIELDED = 'iframe, frame, embed, object, button:disabled, input:disabled, select:disabled, textarea:disabled';
  const shield = () => {
    const now = new Set(picker.on || card ? document.querySelectorAll(SHIELDED) : []);
    for (const [el, e] of shielded) if (!now.has(el)) { e.remove(); shielded.delete(el); }
    for (const el of now) {
      const r = rectOf(el);
      let e = shielded.get(el);
      if (!e) shielded.set(el, e = make('shield', shields));
      put(e, r);
    }
  };

  // The page's element at a place; none on what is fuxx's.
  const under = (x, y) => {
    const el = () => deepAt(x, y) === host ? null : document.elementFromPoint(x, y);
    const first = el();
    if (first) return first;
    // A shield lies over whatever covers its frame too, so it is asked without them.
    shields.hidden = true;
    const behind = el();
    shields.hidden = false;
    return behind;
  };

  // Whose children a box is looked for in: the open dialog's, or the page's; for a dialog inside a shadow root, the
  // element that has it, as far as a selector can say.
  const holdsAll = () => {
    const to = host.parentNode;
    if (to === document.documentElement) return document.body;
    let outer = to;
    while (outer.getRootNode().host) outer = outer.getRootNode().host;
    return outer === to ? to : { children: [outer] };
  };

  const inWindow = (box) => ({ ...box, x: box.x - scrollX, y: box.y - scrollY });
  const rectOfPick = () => pick.el ? rectOf(pick.el) : inWindow(pick.box);

  // Where the pick is in your code, once found.
  let where = '';
  const show = (f, r, words, more) => {
    f.e.hidden = !r;
    if (!r) return;
    put(f.e, r);
    f.size.textContent = `${words} ${Math.round(r.width)}×${Math.round(r.height)}`.trim() + (more ? ' · ' + more : '');
    f.size.classList.toggle('in', r.y < 22);
  };

  const unmark = () => {
    for (const el of document.querySelectorAll(`[${MARK}]`)) el.removeAttribute(MARK);
  };
  const about = () => {
    const page = { url: location.href.slice(0, 8000), title: clip(document.title, 200),
      window: [innerWidth, innerHeight], scroll: [scrollX, scrollY] };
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
  // Asked: it takes nothing more; whoever hears ends it.
  const ask = () => {
    if (!pick) return;
    say('ask', { pick: about() });
    picker.asked = true;
  };
  const comment = () => {
    if (!pick) return;
    // First: its picture is taken as it is now.
    say('comment', { pick: about() });
    openCard(null);
  };

  const boxOf = (a, b) => ({ x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), width: Math.abs(a.x - b.x),
    height: Math.abs(a.y - b.y) });
  const aim = (event) => {
    if (ourAt(event)) return null;
    const el = under(event.clientX, event.clientY);
    return event.altKey && el && el.parentElement ? el.parentElement : el;
  };

  const picker = {
    on: false,
    asked: false,
    start() {
      closeCard();
      this.stop();
      this.on = true;
    },
    stop() {
      if (!this.on) return;
      this.on = this.asked = false;
      unmark();
      pick = hovered = null;
      shield();
      this.draw();
    },
    move(event) {
      if (!this.on) return;
      if (pressed && pressed.from) {
        const to = at(event);
        const { from } = pressed;
        if (pressed.box || Math.hypot(to.x - from.x, to.y - from.y) >= CLICK) pressed.box = boxOf(from, to);
      }
      hovered = pressed || card ? null : aim(event);
    },
    up(event, was) {
      if (was.box) {
        const box = was.box;
        // Only in the dialog, when one is open: the rest can't be used.
        const from = holdsAll();
        const middle = under(box.x + box.width / 2, box.y + box.height / 2);
        const inside = from ? within(box, from, middle).filter((el) => el !== host) : [];
        choose({ box: { ...box, x: box.x + scrollX, y: box.y + scrollY }, inside });
        return;
      }
      const el = aim(event);
      if (el) choose({ el });
    },
    key(event) {
      if (event.key === 'Escape') {
        if (pressed) pressed = null;
        else if (pick) clear();
        else { this.stop(); say('stopped'); sync(); }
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
    },
    draw() {
      if (pick && pick.el && !pick.el.isConnected && !card) clear();
      if (hovered && !hovered.isConnected) hovered = null;
      const drawing = pressed && pressed.box;
      const same = pick && pick.el === hovered;
      show(over, !pressed && hovered && !same ? rectOf(hovered) : null, hovered ? hovered.localName : '');
      show(chosen, pick && !drawing ? rectOfPick() : null, pick && pick.el ? pick.el.localName : '', where);
      show(drawn, drawing, '');
      const r = pick && !card && !this.asked && !(pressed && pressed.from) ? rectOfPick() : null;
      bar.hidden = offScreen(r);
      if (!bar.hidden) beside(bar, r);
    },
    tick() { shield(); },
    scrolled() {
      if (this.on && mouse && !pressed && !card) hovered = aim(mouse);
      shield();
    },
  };

  const askButton = button(bar, 'main', '', ask);
  button(bar, 'comment', 'Comment', comment);
  button(bar, 'close', '×', clear);
