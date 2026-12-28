// Run in the page's own world, where its framework leaves its notes on the elements: for each element that is picked (its
// `data-fuxx-pick`, in order), who rendered it, and who rendered that, as far as a development build says. The body of a
// function without parameters.
const MOST = 6;
const LONG = 8000;
const text = (v) => typeof v === 'string' ? v.slice(0, LONG) : '';
const nameOf = (type) => {
  if (!type || typeof type === 'string') return '';
  return text(type.displayName) || text(type.name) || nameOf(type.render) || nameOf(type.type);
};
// React 19 keeps a stack for each element, those before it a file and a line; both keep who rendered it.
const react = (el) => {
  const key = Object.keys(el).find((k) => k.startsWith('__reactFiber$') || k.startsWith('__reactInternalInstance$'));
  const levels = [];
  for (let at = key && el[key]; at && levels.length < MOST; at = at._debugOwner) {
    const owner = at._debugOwner;
    const from = at._debugSource;
    const stack = at._debugStack;
    if (!owner && !from && !stack) break;
    levels.push({
      component: owner ? nameOf(owner.type) || text(owner.name) : '',
      file: from ? text(from.fileName) : '',
      line: from ? Number(from.lineNumber) || 0 : 0,
      stack: text(stack && (stack.stack || stack)),
    });
  }
  return levels;
};
// Vue keeps the component's file, not the line.
const vue = (el) => {
  const levels = [];
  for (let at = el.__vueParentComponent; at && levels.length < MOST; at = at.parent) {
    const type = at.type || {};
    levels.push({ component: text(type.name) || text(type.__name), file: text(type.__file), line: 0, stack: '' });
  }
  return levels;
};
// Svelte keeps where the element itself is written (before 5, its lines from 0).
const svelte = (el) => {
  const loc = el.__svelte_meta && el.__svelte_meta.loc;
  if (!loc) return [];
  const line = (Number(loc.line) || 0) + ('char' in loc ? 1 : 0);
  return [{ component: '', file: text(loc.file), line, stack: '' }];
};
const all = Array.from(document.querySelectorAll('[data-fuxx-pick]'))
  .sort((a, b) => a.getAttribute('data-fuxx-pick') - b.getAttribute('data-fuxx-pick'));
return all.map((el) => {
  // What a script put in by itself has no note: then what it is in.
  for (let e = el; e; e = e.parentElement) {
    for (const read of [react, vue, svelte]) {
      try {
        const levels = read(e);
        if (levels.length) return levels;
      } catch (_) { /* another framework's, or a page's own */ }
    }
  }
  return [];
});
