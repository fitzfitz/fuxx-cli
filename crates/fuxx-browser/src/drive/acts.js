  // What an agent does to a page. Each act answers {ok: true}, or {error} in words for the agent. What a person's mouse and
  // keys would tell the page is told it, by events of fuxx's making (`isTrusted` is false).
  // Starts after page.js; only constants and functions, nothing runs.
  const done = { ok: true };
  const P = typeof PointerEvent === 'function' ? PointerEvent : MouseEvent;
  // Let the page's own work go on. Not a timer: a page out of sight has its timers held back.
  const tick = () => new Promise((go) => {
    const channel = new MessageChannel();
    channel.port1.onmessage = () => { channel.port1.close(); go(); };
    channel.port2.postMessage(0);
  });
  // Says nothing: Chrome answers a scroll with a promise.
  const inView = (el) => { el.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' }); };
  const middle = (el) => {
    const box = el.getBoundingClientRect();
    return { clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 };
  };
  // What of the page's own is there: fuxx may have a shield over a frame (hold.js).
  const pageAt = (x, y) => document.elementsFromPoint(x, y).find((e) => !e.hasAttribute('data-fuxx-hold')) || document.body;
  const mouse = (el, type, more) => {
    const pointer = type.startsWith('pointer') ? { pointerId: 1, pointerType: 'mouse', isPrimary: true } : {};
    return el.dispatchEvent(new (type.startsWith('pointer') ? P : MouseEvent)(type, { bubbles: true, cancelable: true,
      composed: true, view: window, button: 0, ...pointer, ...more }));
  };

  // The mouse over an element. No script can make `:hover` hold, so the element and what holds it are marked, and the
  // page's own `:hover` rules are there a second time for that mark.
  const MARK = 'data-fuxx-hover';
  let hovered = null;
  let sheet = null;
  const chainOf = (el) => {
    const chain = [];
    for (let e = el; e; e = e.parentElement) chain.push(e);
    return chain;
  };
  const marked = (selector) => selector.replace(/:hover(?![\w-])/g, `[${MARK}]`);
  // A `:hover` rule as it is, with what is nested in it.
  const wholeRule = (rule) => {
    if (!rule.selectorText) return rule.cssText;
    return `${marked(rule.selectorText)} { ${rule.style.cssText} ${Array.from(rule.cssRules || [], wholeRule).join(' ')} }`;
  };
  // The `:hover` rules of `rules`, in what they are in (`@media`, `@layer`, another rule).
  const hoverRules = (rules) => Array.from(rules, (rule) => {
    if (rule.styleSheet) return sheetRules(rule.styleSheet);
    if (rule.selectorText && /:hover(?![\w-])/.test(rule.selectorText)) return wholeRule(rule);
    if (!rule.cssRules || !rule.cssRules.length || !rule.cssText.includes(':hover')) return '';
    const inside = hoverRules(rule.cssRules);
    return inside && `${rule.cssText.slice(0, rule.cssText.indexOf('{'))} { ${inside} }`;
  }).filter(Boolean).join('\n');
  // Another site's sheet can't be read: its rules are left out.
  const sheetRules = (one) => { try { return hoverRules(one.cssRules); } catch (_) { return ''; } };
  const over = (el) => {
    if (el === hovered) return;
    const from = hovered && hovered.isConnected ? hovered : null;
    const was = from ? chainOf(from) : [];
    const now = el ? chainOf(el) : [];
    for (const e of document.querySelectorAll(`[${MARK}]`)) if (!now.includes(e)) e.removeAttribute(MARK);
    for (const e of now) e.setAttribute(MARK, '');
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((s) => s !== sheet);
    sheet = null;
    if (el) {
      const rules = Array.from([...document.styleSheets, ...document.adoptedStyleSheets], sheetRules).join('\n');
      if (rules.trim()) {
        sheet = new CSSStyleSheet();
        sheet.replaceSync(rules);
        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
      }
    }
    hovered = el;
    if (from) {
      const at = { ...middle(from), relatedTarget: el };
      for (const type of ['pointerout', 'mouseout']) mouse(from, type, at);
      for (const e of was) {
        if (!now.includes(e)) for (const type of ['pointerleave', 'mouseleave']) mouse(e, type, { ...at, bubbles: false });
      }
    }
    if (el) {
      const at = { ...middle(el), relatedTarget: from };
      for (const type of ['pointerover', 'mouseover']) mouse(el, type, at);
      for (const e of now.slice().reverse()) {
        if (!was.includes(e)) for (const type of ['pointerenter', 'mouseenter']) mouse(e, type, { ...at, bubbles: false });
      }
      for (const type of ['pointermove', 'mousemove']) mouse(el, type, { ...middle(el) });
    }
  };

  const click = (el) => {
    inView(el);
    const at = middle(el);
    mouse(el, 'pointerdown', { ...at, buttons: 1 });
    const focus = mouse(el, 'mousedown', { ...at, buttons: 1, detail: 1 });
    if (focus && typeof el.focus === 'function') el.focus({ preventScroll: true });
    mouse(el, 'pointerup', at);
    mouse(el, 'mouseup', { ...at, detail: 1 });
    if (typeof el.click === 'function') el.click();
    else mouse(el, 'click', { ...at, detail: 1 });
  };

  const typedInto = (el) => el.localName === 'textarea' || (el.localName === 'input' && !['checkbox', 'radio',
    'button', 'submit', 'reset', 'image', 'file', 'hidden', 'range', 'color'].includes(el.type));
  // Through the browser's own setter: a framework that keeps a field's value hears of the difference.
  const setValue = (el, value) => {
    const proto = { input: HTMLInputElement, textarea: HTMLTextAreaElement, select: HTMLSelectElement }[el.localName].prototype;
    Object.getOwnPropertyDescriptor(proto, 'value').set.call(el, value);
  };
  const changed = (el, text) => {
    el.dispatchEvent(new InputEvent('input', { bubbles: true, composed: true, inputType: 'insertText', data: text }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  };
  // Why a person couldn't type or pick there now.
  const shut = (el, ref) => el.matches(':disabled') ? { error: `${ref} is disabled` }
    : el.readOnly === true ? { error: `${ref} can only be read` } : null;
  const pickOption = (el, ref, text) => {
    const want = text.trim();
    const options = Array.from(el.options);
    const option = options.find((o) => o.value === text || o.label.trim() === want || o.text.trim() === want);
    if (!option) {
      const names = options.slice(0, 20).map((o) => clip(o.label, 40)).join(', ') + (options.length > 20 ? ', …' : '');
      return { error: `no option ${JSON.stringify(text)} in ${ref} (it has: ${names})` };
    }
    setValue(el, option.value);
    changed(el, text);
    return done;
  };
  const fill = (el, { ref, text }) => {
    const no = shut(el, ref);
    if (no) return no;
    inView(el);
    if (typeof el.focus === 'function') el.focus({ preventScroll: true });
    const tag = el.localName;
    if (tag === 'select') return pickOption(el, ref, text);
    if (typedInto(el)) {
      setValue(el, text);
      changed(el, text);
      return done;
    }
    if (el.isContentEditable) {
      el.textContent = text;
      el.dispatchEvent(new InputEvent('input', { bubbles: true, composed: true,
        inputType: 'insertText', data: text }));
      return done;
    }
    return { error: ref + ' is not a text field' };
  };

  const press = ({ key }) => {
    const NAMED = { Enter: 13, Tab: 9, Escape: 27, Backspace: 8, ArrowLeft: 37, ArrowUp: 38,
      ArrowRight: 39, ArrowDown: 40 };
    const isChar = Array.from(key).length === 1;
    // Own keys only: `constructor` or `toString` is not a key.
    const named = Object.prototype.hasOwnProperty.call(NAMED, key);
    if (!named && !isChar) {
      return { error: 'unknown key ' + JSON.stringify(key) +
        ' (use Enter, Tab, Escape, Backspace, an arrow key or one character)' };
    }
    let code = key;
    let keyCode = NAMED[key];
    if (isChar) {
      const upper = key.toUpperCase();
      keyCode = key.length === 1 ? upper.charCodeAt(0) : 0;
      code = /^[A-Z]$/.test(upper) ? 'Key' + upper : /^[0-9]$/.test(key) ? 'Digit' + key
        : key === ' ' ? 'Space' : '';
    }
    const active = document.activeElement;
    const target = active && active !== document.documentElement ? active : document.body;
    if (!target) return done;
    const send = (type, legacy) => {
      // Older handlers read keyCode, which and charCode.
      return target.dispatchEvent(new KeyboardEvent(type, { key, code, bubbles: true, cancelable: true,
        composed: true, view: window, ...legacy }));
    };
    const legacy = { keyCode, which: keyCode, charCode: 0 };
    let go = send('keydown', legacy);
    if (go && (isChar || key === 'Enter')) {
      const charCode = isChar ? key.charCodeAt(0) : 13;
      go = send('keypress', { keyCode: charCode, which: charCode, charCode });
    }
    if (go) {
      const tag = target.localName;
      const typed = typedInto(target);
      // Insert `text` at the caret, or (with null) delete the character before it.
      const edit = (text) => {
        if (typed) {
          const v = target.value;
          let start = null;
          let end = null;
          try { start = target.selectionStart; end = target.selectionEnd; } catch (_) {}
          if (start === null || end === null) { start = v.length; end = v.length; }
          if (text === null && start === end && start > 0) start -= 1;
          const insert = text === null ? '' : text;
          setValue(target, v.slice(0, start) + insert + v.slice(end));
          try { target.setSelectionRange(start + insert.length, start + insert.length); } catch (_) {}
          target.dispatchEvent(new InputEvent('input', { bubbles: true, composed: true,
            inputType: text === null ? 'deleteContentBackward' : 'insertText', data: text }));
        } else if (target.isContentEditable) {
          if (text === null) document.execCommand('delete', false);
          else document.execCommand('insertText', false, text);
        }
      };
      if (isChar) edit(key);
      else if (key === 'Backspace') edit(null);
      else if (key === 'Tab') {
        const order = (e) => (e.tabIndex > 0 ? e.tabIndex : Infinity);
        const stops = Array.from(document.querySelectorAll('a[href], area[href], button, input, ' +
            'select, textarea, summary, iframe, [tabindex], [contenteditable]'))
          .filter((e) => !e.disabled && e.tabIndex >= 0 && e.type !== 'hidden' &&
            e.getClientRects().length > 0)
          .sort((a, b) => order(a) - order(b));
        if (stops.length) stops[(stops.indexOf(target) + 1) % stops.length].focus();
      } else if (key === 'Enter') {
        if (tag === 'input' && target.form) {
          const form = target.form;
          const submit = Array.from(form.elements).find((e) => e.type === 'submit' ||
            (e.localName === 'input' && e.type === 'image'));
          if (submit) { if (!submit.disabled) submit.click(); }
          else if (typeof form.requestSubmit === 'function') form.requestSubmit();
          else form.submit();
        } else if (tag === 'textarea' || target.isContentEditable) edit('\n');
        else if (tag === 'a' || tag === 'button' || tag === 'summary' ||
          target.getAttribute('role') === 'button' || target.getAttribute('role') === 'link') {
          target.click();
        }
      }
    }
    send('keyup', legacy);
    return done;
  };

  // `pages` of what `el` shows, or of the page: of its largest scrolling part when it doesn't scroll itself.
  const scrolls = (el) => el.scrollHeight > el.clientHeight + 1 && /^(auto|scroll|overlay)$/.test(styleOf(el).overflowY);
  const scroll = ({ ref, pages }) => {
    let el = ref === null ? null : elementOf(ref);
    if (ref !== null && !el) return { error: 'unknown ref ' + ref };
    if (pages === null) { inView(el); return done; }
    const root = document.scrollingElement || document.documentElement;
    if (el) {
      while (el && !scrolls(el)) el = el.parentElement;
    } else if (root.scrollHeight <= root.clientHeight + 1) {
      const area = (e) => e.clientWidth * e.clientHeight;
      for (const e of document.querySelectorAll('*')) {
        if ((!el || area(e) > area(el)) && e.scrollHeight > e.clientHeight + 1 && scrolls(e)) el = e;
      }
    }
    el = el || root;
    el.scrollBy({ top: pages * el.clientHeight, behavior: 'instant' });
    return done;
  };

  const select = (el, { ref, text }) => {
    if (el.localName !== 'select') return { error: `${ref} is not a list to select from (click it, then click a choice)` };
    const no = shut(el, ref);
    if (no) return no;
    inView(el);
    return pickOption(el, ref, text);
  };

  const check = (el, { ref, on }) => {
    const role = roleOf(el);
    const native = el.localName === 'input' && ['checkbox', 'radio'].includes(el.type);
    if (!native && !['checkbox', 'radio', 'switch', 'menuitemcheckbox', 'menuitemradio'].includes(role)) {
      return { error: `${ref} can't be checked` };
    }
    const is = () => native ? el.checked : el.getAttribute('aria-checked') === 'true';
    if (is() === on) return done;
    if (!on && role.endsWith('radio')) return { error: `${ref} is a radio button: check another one instead` };
    click(el);
    // A component may say so later; the browser's own box is changed by now or won't be.
    return native && is() !== on ? { error: `${ref} stayed as it was` } : done;
  };

  // The file field `el` stands for: itself, its label's, or the only one near it.
  const fileField = (el) => {
    const files = 'input[type=file]';
    if (el.matches(files)) return el;
    if (el.control && el.control.matches(files)) return el.control;
    for (let e = el; e; e = e.parentElement) {
      const inside = e.querySelectorAll(files);
      if (inside.length) return inside.length === 1 ? inside[0] : null;
    }
    return null;
  };
  const upload = (el, { ref, name, mime, base64 }) => {
    const field = fileField(el);
    if (!field) return { error: `${ref} takes no file` };
    if (field.disabled) return { error: `the file field of ${ref} can't be used now` };
    const text = atob(base64);
    const bytes = new Uint8Array(text.length);
    for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
    const data = new DataTransfer();
    data.items.add(new File([bytes], name, { type: mime }));
    field.files = data.files;
    for (const type of ['input', 'change']) field.dispatchEvent(new Event(type, { bubbles: true, composed: type === 'input' }));
    return done;
  };

  const drag = async (el, { to: other }) => {
    const to = elementOf(other);
    if (!to) return { error: 'unknown ref ' + other };
    inView(el);
    const from = middle(el);
    const held = { ...from, buttons: 1 };
    mouse(el, 'pointerdown', held);
    mouse(el, 'mousedown', { ...held, detail: 1 });
    await tick();
    const dragged = el.closest('[draggable="true"]') || (el.draggable ? el : null);
    if (dragged) return drop(dragged, to, from);
    // A page that follows the mouse itself: to the other in steps, over what is there on the way.
    const end = middle(to);
    const STEPS = 8;
    for (let i = 1; i <= STEPS; i++) {
      const at = { clientX: from.clientX + (end.clientX - from.clientX) * i / STEPS,
        clientY: from.clientY + (end.clientY - from.clientY) * i / STEPS, buttons: 1 };
      const under = i === STEPS ? to : pageAt(at.clientX, at.clientY);
      for (const type of ['pointermove', 'mousemove']) mouse(under, type, at);
      await tick();
    }
    for (const type of ['pointerup', 'mouseup']) mouse(to, type, middle(to));
    return done;
  };
  const drop = async (el, to, from) => {
    const dataTransfer = new DataTransfer();
    const send = (on, type, at) => on.dispatchEvent(new DragEvent(type, { bubbles: true, composed: true, view: window,
      cancelable: !['dragleave', 'dragend'].includes(type), dataTransfer, ...at }));
    if (!send(el, 'dragstart', from)) {
      for (const type of ['pointerup', 'mouseup']) mouse(el, type, from);
      return { error: "the page doesn't let it be dragged now" };
    }
    mouse(el, 'pointercancel', from);
    await tick();
    const at = middle(to);
    send(to, 'dragenter', at);
    // The page takes a drop by refusing what the browser does with it by itself.
    let taken = false;
    for (let i = 0; i < 2; i++) { taken = !send(to, 'dragover', at); await tick(); }
    send(to, taken ? 'drop' : 'dragleave', at);
    send(el, 'dragend', at);
    return taken ? done : { error: `${refOf(to)} takes nothing dropped on it` };
  };

  const onElement = {
    click,
    fill,
    hover: (el) => inView(el),
    select,
    check,
    upload,
    drag,
  };
  const act = (name, what) => {
    watch(true);
    if (name === 'press' || name === 'scroll') {
      over(null);
      return name === 'press' ? press(what) : scroll(what);
    }
    const el = elementOf(what.ref);
    if (!el) return { error: 'unknown ref ' + what.ref };
    // The mouse goes along to what is used next: a menu it opened stays open while something in it is clicked.
    if (name === 'hover') inView(el);
    if (name === 'hover' || hovered) over(el);
    return onElement[name](el, what) || done;
  };
