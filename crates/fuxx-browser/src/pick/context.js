  // What fuxx says of an element (after names.js, whose functions it uses): `describe`, and `within` for a box's.
  const MAX_HTML = 20000;
  const MAX_INSIDE = 8;
  const MAX_WALKED = 20000;
  const PICTURES = 'img, video, canvas, svg';
  const STYLES = ['display', 'position', 'color', 'background-color', 'font-family', 'font-size', 'font-weight',
    'padding', 'margin', 'border', 'border-radius', 'gap'];
  // What a style is when nobody set it: not worth a word.
  const PLAIN = ['none', 'normal', 'static', '0px', 'rgba(0, 0, 0, 0)', '0px none'];

  const rectOf = (el) => {
    const { x, y, width, height } = el.getBoundingClientRect();
    return { x, y, width, height };
  };

  const selectorOf = (el) => {
    const only = (selector) => {
      try {
        const found = document.querySelectorAll(selector);
        return found.length === 1 && found[0] === el;
      } catch (_) { return false; }
    };
    // One that stands by itself: a test id, else an id.
    const own = (e) => {
      const tries = [];
      for (const name of ['data-testid', 'data-test', 'data-cy']) {
        const value = e.getAttribute(name);
        if (value) tries.push(`[${name}="${CSS.escape(value)}"]`);
      }
      const id = e.getAttribute('id');
      if (id) tries.push('#' + CSS.escape(id));
      return tries.find((s) => {
        const found = document.querySelectorAll(s);
        return found.length === 1 && found[0] === e;
      });
    };
    const mine = own(el);
    if (mine) return mine;
    let path = '';
    for (let e = el; e; e = e.parentElement) {
      const anchor = e === el ? undefined : own(e);
      let part = anchor;
      if (!part) {
        const tag = CSS.escape(e.localName);
        const alike = e.parentElement
          ? Array.from(e.parentElement.children).filter((c) => c.localName === e.localName && c !== host) : [e];
        part = alike.length > 1 ? `${tag}:nth-of-type(${alike.indexOf(e) + 1})` : tag;
      }
      path = path ? `${part} > ${path}` : part;
      if (only(path)) return path;
      if (anchor) break;
    }
    return path;
  };

  // `host`: fuxx's own layer (stage.js), which may be in it.
  const htmlOf = (el) => (el.contains(host) ? el.outerHTML.replace(host.outerHTML, () => '') : el.outerHTML)
    .slice(0, MAX_HTML).replace(/ data-fuxx-(?:pick|ref)="[^"]*"/g, '');
  const describe = (el) => {
    const role = roleOf(el);
    const s = getComputedStyle(el);
    return {
      selector: selectorOf(el),
      tag: el.localName,
      role,
      // Without a role, only a name someone gave it: else a block's name would be all its text.
      name: role ? nameOf(el, 80) : labelled(el, 80),
      text: clip(textOf(el), 400),
      html: htmlOf(el),
      styles: STYLES.map((name) => [name, s.getPropertyValue(name)])
        .filter(([, value]) => value && !PLAIN.includes(value) && !value.startsWith('0px none')),
      rect: rectOf(el),
    };
  };

  // The main elements in `box`, looked for under `from`, `at` being the element at the box's middle: the outermost
  // ones at least 80% inside, in reading order; else the smallest that holds the box. On a picture: none.
  const within = (box, from, at) => {
    const right = box.x + box.width;
    const bottom = box.y + box.height;
    const holds = (r) => r.left <= box.x && r.top <= box.y && r.right >= right && r.bottom >= bottom;
    const picture = at && at.closest(PICTURES);
    if (picture && holds(picture.getBoundingClientRect())) return [];
    const found = [];
    let walked = 0;
    const visit = (el) => {
      if (++walked > MAX_WALKED || (gone(el) && el.localName !== 'svg')) return;
      const r = el.getBoundingClientRect();
      const wide = Math.min(r.right, right) - Math.max(r.left, box.x);
      const high = Math.min(r.bottom, bottom) - Math.max(r.top, box.y);
      if (shown(el) && wide > 0 && high > 0 && wide * high >= 0.8 * r.width * r.height) {
        found.push([el, r]);
        return;
      }
      if (el.localName !== 'svg') for (const child of el.children) visit(child);
    };
    for (const child of from.children) visit(child);
    if (found.length) {
      const row = (r) => Math.round(r.top / 8);
      found.sort(([, a], [, b]) => row(a) - row(b) || a.left - b.left);
      return found.slice(0, MAX_INSIDE).map(([el]) => el);
    }
    let holder = at;
    while (holder && !holds(holder.getBoundingClientRect())) holder = holder.parentElement;
    return holder ? [holder] : [];
  };
