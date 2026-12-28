  // What an element is to a person: its role, name, text and value. The first part of the snapshot script and of the
  // picker's; only constants and functions, nothing runs.
  const SKIP = new Set(['script', 'style', 'noscript', 'template', 'head', 'svg']);
  const CONTROLS = new Set(['button', 'link', 'textbox', 'searchbox', 'checkbox', 'radio',
    'switch', 'combobox', 'listbox', 'slider', 'spinbutton', 'tab', 'menuitem',
    'menuitemcheckbox', 'menuitemradio', 'option', 'treeitem']);
  const LANDMARKS = new Set(['banner', 'navigation', 'main', 'contentinfo', 'complementary',
    'search', 'form', 'region']);
  const NOT_TYPED = ['button', 'submit', 'reset', 'image', 'file', 'hidden'];
  const styles = new WeakMap();
  const styleOf = (el) => {
    let s = styles.get(el);
    if (!s) { s = getComputedStyle(el); styles.set(el, s); }
    return s;
  };
  // Whitespace collapsed, cut to `max` characters, and never half a surrogate pair (which
  // JSON parsers refuse).
  const clip = (text, max) => {
    let s = String(text == null ? '' : text).replace(/\s+/g, ' ').trim();
    if (s.length > max) s = s.slice(0, max - 1) + '…';
    return typeof s.toWellFormed === 'function' ? s.toWellFormed() : s;
  };
  const gone = (el) => SKIP.has(el.localName) || el.getAttribute('aria-hidden') === 'true' ||
    styleOf(el).display === 'none';
  const shown = (el) => {
    const v = styleOf(el).visibility;
    if (v === 'hidden' || v === 'collapse') return false;
    const box = el.getBoundingClientRect();
    return box.width > 0 && box.height > 0;
  };
  const isBlock = (el) => {
    const d = styleOf(el).display;
    return d !== 'contents' && d !== 'none' && !d.startsWith('inline');
  };
  const isEditableRoot = (el) => el.isContentEditable &&
    !(el.parentElement && el.parentElement.isContentEditable);
  const isField = (el) => ['input', 'select', 'textarea'].includes(el.localName) ||
    isEditableRoot(el);
  // All the text inside `el`, as a name: hidden parts and fields left out, image alts in.
  const textOf = (el) => {
    let out = '';
    for (const n of el.childNodes) {
      if (out.length > 1000) break;
      if (n.nodeType === 3) out += n.data;
      else if (n.nodeType === 1 && !gone(n) && !isField(n)) {
        if (n.localName === 'img') out += ' ' + (n.getAttribute('alt') || '') + ' ';
        else if (n.localName === 'br') out += ' ';
        else out += textOf(n);
      }
    }
    return out;
  };
  // The text of a block's inline content; nested blocks are listed on their own, and labels
  // and controls other than links already name a control.
  const ownText = (el) => {
    let out = '';
    for (const n of el.childNodes) {
      if (out.length > 1000) break;
      if (n.nodeType === 3) out += n.data;
      else if (n.nodeType === 1 && !gone(n) && !isBlock(n) && !isField(n) &&
          n.localName !== 'label' && !(CONTROLS.has(roleOf(n)) && roleOf(n) !== 'link')) {
        if (n.localName === 'img') out += ' ' + (n.getAttribute('alt') || '') + ' ';
        else if (n.localName === 'br') out += ' ';
        else out += ownText(n);
      }
    }
    return out;
  };
  const roleOf = (el) => {
    const explicit = (el.getAttribute('role') || '').trim().split(/\s+/)[0].toLowerCase();
    if (explicit && explicit !== 'none' && explicit !== 'presentation' &&
        explicit !== 'generic') return explicit;
    const tag = el.localName;
    switch (tag) {
      case 'a': case 'area': return el.hasAttribute('href') ? 'link' : '';
      case 'button': case 'summary': return 'button';
      case 'select': return el.multiple || el.size > 1 ? 'listbox' : 'combobox';
      case 'textarea': return 'textbox';
      case 'input': {
        const t = el.type;
        if (t === 'hidden') return '';
        if (NOT_TYPED.includes(t)) return 'button';
        if (t === 'checkbox' || t === 'radio') return t;
        if (t === 'range') return 'slider';
        if (t === 'number') return 'spinbutton';
        if (el.hasAttribute('list')) return 'combobox';
        return t === 'search' ? 'searchbox' : 'textbox';
      }
      case 'h1': case 'h2': case 'h3': case 'h4': case 'h5': case 'h6': return 'heading';
      case 'img': return (el.getAttribute('alt') || '').trim() ? 'img' : '';
      case 'nav': return 'navigation';
      case 'main': return 'main';
      case 'aside': return 'complementary';
      case 'search': return 'search';
      case 'header': case 'footer':
        if (el.closest('article, aside, main, nav, section') !== null) return '';
        return tag === 'header' ? 'banner' : 'contentinfo';
    }
    return '';
  };
  const labelled = (el, max) => {
    let n = clip(el.getAttribute('aria-label'), max);
    if (n) return n;
    const ids = (el.getAttribute('aria-labelledby') || '').trim();
    if (ids) {
      n = clip(ids.split(/\s+/).map((id) => {
        const t = document.getElementById(id);
        return t ? textOf(t) : '';
      }).join(' '), max);
    }
    return n;
  };
  const nameOf = (el, max) => {
    let n = labelled(el, max);
    if (n) return n;
    if (el.labels && el.labels.length) {
      n = clip(Array.from(el.labels, textOf).join(' '), max);
      if (n) return n;
    }
    for (const a of ['placeholder', 'alt']) {
      n = clip(el.getAttribute(a), max);
      if (n) return n;
    }
    if (el.localName === 'input' && NOT_TYPED.includes(el.type)) {
      n = clip(el.type === 'file' ? '' : el.value, max);
      if (n) return n;
      if (el.type === 'submit' || el.type === 'reset') return el.type === 'submit' ? 'Submit' : 'Reset';
    } else if (!isField(el)) {
      n = clip(textOf(el), max);
      if (n) return n;
    }
    return clip(el.getAttribute('title'), max);
  };
  const valueOf = (el, role) => {
    const tag = el.localName;
    if (tag === 'input') {
      if (el.type === 'checkbox' || el.type === 'radio') return el.checked ? 'checked' : 'unchecked';
      if (NOT_TYPED.includes(el.type)) return '';
      if (el.type === 'password') return el.value ? '•••' : '';
      return clip(el.value, 200);
    }
    if (tag === 'textarea') return clip(el.value, 200);
    if (tag === 'select') return clip(Array.from(el.selectedOptions, (o) => o.label).join(', '), 200);
    if (role === 'checkbox' || role === 'radio' || role === 'switch') {
      const c = el.getAttribute('aria-checked');
      return c === 'true' ? 'checked' : c === 'mixed' ? 'mixed' : 'unchecked';
    }
    if (isEditableRoot(el)) return clip(textOf(el), 200);
    return '';
  };
