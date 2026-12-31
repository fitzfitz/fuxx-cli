  // What an agent sees of a page: its outline, and the parts it looks for. A ref stands for an element from the first time
  // it is told until the element leaves the page: kept here, in fuxx's world, where the page can neither read nor make one.
  // Starts after names.js; only constants and functions, nothing runs.
  const MAX_NODES = 1000;
  const MAX_FOUND = 50;
  const refs = new Map();
  const refOfElement = new WeakMap();
  let lastRef = 0;
  const refOf = (el) => {
    let ref = refOfElement.get(el);
    if (!ref) {
      ref = 'e' + ++lastRef;
      refOfElement.set(el, ref);
      refs.set(ref, new WeakRef(el));
    }
    return ref;
  };
  const elementOf = (ref) => {
    const held = refs.get(ref);
    const el = held && held.deref();
    return el && el.isConnected && el.ownerDocument === document ? el : null;
  };
  // A form with a field called `children` has that in place of its own.
  const childrenOf = Object.getOwnPropertyDescriptor(Element.prototype, 'children').get;
  const kids = (el) => childrenOf.call(el);
  // What `el` is when it is something to act on, else ''.
  const controlOf = (el) => {
    const role = roleOf(el);
    if (CONTROLS.has(role)) return role;
    if (isEditableRoot(el)) return 'textbox';
    return el.hasAttribute('onclick') ? 'clickable' : '';
  };
  const levelOf = (el) => {
    const m = /^h([1-6])$/.exec(el.localName);
    const level = m ? Number(m[1]) : parseInt(el.getAttribute('aria-level'), 10) || 2;
    return Math.min(Math.max(level, 1), 6);
  };
  const controlNode = (el, role) => {
    const node = { role, name: nameOf(el, 80), ref: refOf(el) };
    const value = valueOf(el, role);
    if (value) node.value = value;
    return node;
  };
  const outline = () => {
    for (const [ref, held] of refs) if (!held.deref()) refs.delete(ref);
    const nodes = [];
    const add = (node) => { if (nodes.length < MAX_NODES) nodes.push(node); };
    // `quiet`: inside a control or a heading, whose text is already its name.
    const visit = (el, quiet) => {
      if (nodes.length >= MAX_NODES || gone(el)) return;
      const role = roleOf(el);
      const control = controlOf(el);
      if (control) {
        if (shown(el)) add(controlNode(el, control));
        quiet = true;
      } else if (role === 'heading') {
        if (shown(el)) add({ role, name: nameOf(el, 200), level: levelOf(el) });
        quiet = true;
      } else if (LANDMARKS.has(role)) {
        if (shown(el)) add({ role, name: labelled(el, 80) });
      } else if (role === 'img') {
        if (!quiet && shown(el)) add({ role, name: nameOf(el, 200) });
        return;
      } else if (!quiet && isBlock(el) && shown(el)) {
        const text = clip(ownText(el), 200);
        if (text) add({ role: 'text', name: text });
      }
      for (const child of kids(el)) visit(child, quiet);
    };
    if (document.body) visit(document.body, false);
    return { url: location.href, title: clip(document.title, 200), nodes };
  };
  // When anything in the page last changed, while an agent waits for what its act causes.
  let changedAt = 0;
  const watcher = new MutationObserver(() => { changedAt = performance.now(); });
  const watch = (on) => {
    watcher.disconnect();
    if (!on) return;
    changedAt = performance.now();
    watcher.observe(document, { subtree: true, childList: true, characterData: true, attributes: true });
  };
  // Which document this is. Not `performance.timeOrigin` alone: WebKit works that out anew each time, and it can move.
  const page = `${performance.timeOrigin} ${Math.random()}`;
  const still = () => ({ page, quiet: Math.round(performance.now() - changedAt) });
  const see = () => { watch(false); return { page, snapshot: outline() }; };
  const has = (text, what) => clip(text, 1000).toLowerCase().includes(clip(what, 1000).toLowerCase());
  // `el` found: a line of its own, with a ref whatever it is.
  const foundNode = (el) => {
    const control = controlOf(el);
    if (control) return controlNode(el, control);
    const role = roleOf(el);
    const node = { role: role || 'text', name: nameOf(el, 200), ref: refOf(el) };
    if (role === 'heading') node.level = levelOf(el);
    return node;
  };
  const TEST_IDS = ['data-testid', 'data-test', 'data-cy'];
  // The elements in sight that are `what`, by their role (called `name`, if given), text, label or test id.
  const find = (by, what, name) => {
    const found = new Set();
    const is = {
      role: (el) => (controlOf(el) || roleOf(el)) === what.trim().toLowerCase() &&
        (name === null || has(nameOf(el, 200), name)),
      label: (el) => (isField(el) || controlOf(el) !== '') && has(nameOf(el, 200), what),
      testid: (el) => TEST_IDS.some((id) => el.getAttribute(id) === what),
    }[by];
    // The control a text is in, else the smallest element that has it. Whether `el` has it.
    const seek = (el, control) => {
      if (found.size >= MAX_FOUND || gone(el)) return false;
      if (controlOf(el)) control = el;
      let inside = false;
      for (const child of kids(el)) inside = seek(child, control) || inside;
      if (inside) return true;
      if (!shown(el) || !has(controlOf(el) ? nameOf(el, 200) : textOf(el), what)) return false;
      found.add(control || el);
      return true;
    };
    const visit = (el) => {
      if (found.size >= MAX_FOUND || gone(el)) return;
      if (shown(el) && is(el)) found.add(el);
      for (const child of kids(el)) visit(child);
    };
    if (document.body) { if (by === 'text') seek(document.body, null); else visit(document.body); }
    return Array.from(found, foundNode);
  };
