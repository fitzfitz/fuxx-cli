  // Something of fuxx's over a page: an element with a closed shadow root, `css` for what is put in it. Not on the page
  // yet. A sheet of the script's own isn't the page's inline style, which its Content-Security-Policy may forbid.
  // `name` is a mark on it, not a name of its own: a page can define any element with one, and would be handed the root.
  const closedRoot = (name, css) => {
    const host = document.createElement('div');
    host.setAttribute(name, '');
    // Set on the element itself and important: no style of the page's gets past them.
    for (const [key, value] of Object.entries({ all: 'initial', position: 'fixed', inset: '0', width: '100%',
      height: '100%', display: 'block', overflow: 'visible', 'pointer-events': 'none', 'z-index': '2147483647' })) {
      host.style.setProperty(key, value, 'important');
    }
    const root = host.attachShadow({ mode: 'closed' });
    try {
      const sheet = new CSSStyleSheet();
      sheet.replaceSync(css);
      root.adoptedStyleSheets = [sheet];
    } catch (_) {
      root.append(Object.assign(document.createElement('style'), { textContent: css }));
    }
    return { host, root };
  };
  // Above whatever the page has in its top layer: it must be on the page.
  const onTop = (host) => {
    if (typeof host.showPopover !== 'function') return;
    host.setAttribute('popover', 'manual');
    try { host.hidePopover(); } catch (_) {}
    try { host.showPopover(); } catch (_) {}
  };
