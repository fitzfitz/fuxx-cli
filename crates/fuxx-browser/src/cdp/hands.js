// What a Chrome without a window doesn't show or do for a person's mouse and keys (Browser 3), in fuxx's own world of every
// frame: the pointer's shape, the field that is written in, a list to choose from, and the Mac's clipboard. fuxx is told
// (`fuxxHands`, one thing at a time); it asks for `fuxxChooses`, `fuxxCopies` and `fuxxPastes`.
{
  const tell = globalThis.fuxxHands;
  const say = (what, how) => tell(JSON.stringify({ [what]: how }));
  // Where this frame is in the page; one from another site can't know.
  const corner = () => {
    let [x, y] = [0, 0];
    try {
      for (let w = window; w !== w.parent && w.frameElement; w = w.parent) {
        const at = w.frameElement.getBoundingClientRect();
        x += at.left + w.frameElement.clientLeft;
        y += at.top + w.frameElement.clientTop;
      }
    } catch (_) { /* as far as it is known */ }
    return [x, y];
  };
  const placed = (r) => {
    const [x, y] = corner();
    return [r.left + x, r.top + y, r.width, r.height];
  };
  const active = () => {
    let el = document.activeElement;
    while (el && el.shadowRoot && el.shadowRoot.activeElement) el = el.shadowRoot.activeElement;
    return el;
  };

  let shape = '';
  const isText = (el, x, y) => {
    if (getComputedStyle(el).userSelect === 'none') return false;
    const caret = document.caretRangeFromPoint(x, y);
    if (!caret || caret.startContainer.nodeType !== Node.TEXT_NODE || caret.startContainer.parentElement !== el) return false;
    const line = document.createRange();
    line.selectNodeContents(caret.startContainer);
    return Array.from(line.getClientRects()).some((r) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom);
  };
  addEventListener('mousemove', (e) => {
    const el = e.composedPath()[0];
    if (!(el instanceof Element)) return;
    // `url(…) 4 4, pointer`: a picture isn't fetched, what stands in for it is shown.
    let next = getComputedStyle(el).cursor.split(',').pop().trim();
    if (next === 'auto') next = isText(el, e.clientX, e.clientY) ? 'text' : 'default';
    if (next !== shape) say('pointer', shape = next);
  }, { capture: true, passive: true });

  const TYPED = new Set(['text', 'search', 'url', 'tel', 'email', 'password', 'number', 'date', 'time', 'month', 'week', 'datetime-local']);
  const isField = (el) => !!el && !el.disabled && !el.readOnly &&
    (el.localName === 'textarea' || (el.localName === 'input' && TYPED.has(el.type)) || el.isContentEditable);
  // A frame of another site says nothing of what is in it, and nothing of fuxx's need be there: it may be written in.
  const isAnothers = (el) => {
    if (!el || (el.localName !== 'iframe' && el.localName !== 'frame')) return false;
    try { return !el.contentDocument; } catch (_) { return true; }
  };
  let field = 'null';
  const follow = () => {
    const el = active();
    let at = null;
    if (isField(el)) {
      at = el.getBoundingClientRect();
      const written = el.isContentEditable && getSelection().rangeCount && getSelection().getRangeAt(0).getClientRects()[0];
      if (written) at = written;
    } else if (isAnothers(el)) {
      // Where in it isn't known: at its top, which is likelier to be in sight than its end.
      const { left, top, width, height } = el.getBoundingClientRect();
      at = { left, top, width, height: Math.min(height, 24) };
    }
    const next = JSON.stringify(at && placed(at).map(Math.round));
    if (next !== field) say('field', JSON.parse(field = next));
  };
  let due = false;
  const soon = () => {
    if (due) return;
    due = true;
    requestAnimationFrame(() => { due = false; follow(); });
  };
  for (const when of ['focusin', 'focusout', 'input', 'scroll']) addEventListener(when, soon, { capture: true, passive: true });
  document.addEventListener('selectionchange', soon);
  // The focus goes into a frame, and comes back.
  for (const when of ['blur', 'focus']) addEventListener(when, soon);

  // A closed list to choose from opens in a window of its own, which isn't there: fuxx draws it.
  let choosing = null;
  const listOf = (e) => {
    const el = e.composedPath()[0];
    const list = el instanceof Element && el.closest('select');
    if (!list || !e.isTrusted || list.disabled || list.multiple || list.size > 1) return null;
    return getComputedStyle(list).appearance === 'base-select' ? null : list;
  };
  const opens = (e, list) => {
    e.preventDefault();
    list.focus();
    choosing = list;
    const clip = (text) => text.trim().replace(/\s+/g, ' ').slice(0, 200);
    const options = Array.from(list.options).slice(0, 2000).map((option) => {
      const group = option.parentElement.localName === 'optgroup' ? option.parentElement : null;
      return { label: clip(option.label), group: group && clip(group.label), on: !option.disabled && !(group && group.disabled) };
    });
    say('choices', { at: placed(list.getBoundingClientRect()), options, chosen: list.selectedIndex });
  };
  addEventListener('mousedown', (e) => {
    const list = e.button === 0 && listOf(e);
    if (list) opens(e, list);
  }, true);
  addEventListener('keydown', (e) => {
    const list = [' ', 'ArrowDown', 'ArrowUp'].includes(e.key) && !e.metaKey && !e.ctrlKey && listOf(e);
    if (list) opens(e, list);
  }, true);
  globalThis.fuxxChooses = (index) => {
    const list = choosing;
    choosing = null;
    if (!list || !list.isConnected || !list.options[index] || list.selectedIndex === index) return;
    list.selectedIndex = index;
    for (const type of ['input', 'change']) list.dispatchEvent(new Event(type, { bubbles: true, composed: type === 'input' }));
  };

  const selected = () => {
    const el = active();
    if (el && el.type === 'password') return '';
    if (el && typeof el.selectionStart === 'number') return el.value.slice(el.selectionStart, el.selectionEnd);
    return String(getSelection());
  };
  // The focus is in a frame of this one: that one's own.
  const inFrame = (name, ...args) => {
    const el = active();
    try {
      const inside = el && el.localName === 'iframe' && el.contentWindow;
      return inside && inside.document && inside[name] ? [inside[name](...args)] : null;
    } catch (_) {
      return null;
    }
  };
  globalThis.fuxxCopies = (cuts) => {
    const inside = inFrame('fuxxCopies', cuts);
    if (inside) return inside[0];
    let text = null;
    const hear = (e) => {
      if (e.defaultPrevented) {
        text = e.clipboardData.getData('text/plain');
        return;
      }
      text = selected();
      e.preventDefault();
      if (cuts && text) queueMicrotask(() => document.execCommand('delete'));
    };
    const type = cuts ? 'cut' : 'copy';
    // With nothing selected Chrome asks this first; then the page hears of it all the same.
    const may = (e) => e.preventDefault();
    addEventListener('before' + type, may, true);
    addEventListener(type, hear);
    document.execCommand(type);
    removeEventListener(type, hear);
    removeEventListener('before' + type, may, true);
    return text === null ? selected() : text;
  };
  // Whether the page leaves the text to fuxx to write.
  globalThis.fuxxPastes = (text) => {
    const inside = inFrame('fuxxPastes', text);
    if (inside) return inside[0];
    const clipboardData = new DataTransfer();
    clipboardData.setData('text/plain', text);
    return (active() || document).dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true, composed: true }));
  };
}
