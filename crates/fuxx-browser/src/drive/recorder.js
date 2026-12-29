// Put into every page before its own scripts, in the page's world: keeps the last lines of its console and the last requests
// its scripts made, for an agent that asks. What it stands in for is called with the same arguments and gives back the same
// value, and still reads as the browser's own. The page can see it and lie to it: what it keeps is the page's word.
(() => {
  const KEPT = 200;
  const LONG = 500;
  const key = Symbol.for('fuxx.recorder');
  if (window[key]) return;
  // The page may replace any of these later.
  const { apply, getOwnPropertyDescriptor, defineProperty } = Reflect;
  const { shift } = Array.prototype;
  const { then } = Promise.prototype;
  const { get, set } = WeakMap.prototype;
  const listen = EventTarget.prototype.addEventListener;
  const { now } = Date;
  const Address = URL;
  const text = String;
  const base = () => document.baseURI;

  const lines = [];
  const requests = [];
  let last = 0;
  // Numbers go up from one page to the next too: each is at least the time.
  const number = () => { last = Math.max(last + 1, now()); return last; };
  const keep = (list, entry) => {
    list[list.length] = entry;
    if (list.length > KEPT) apply(shift, list, []);
    return entry;
  };
  const cut = (s) => {
    const short = s.length > LONG ? s.slice(0, LONG - 1) + '…' : s;
    return typeof short.toWellFormed === 'function' ? short.toWellFormed() : short;
  };
  const line = (level, said, url) => keep(lines, { n: number(), level, text: cut(said), url: url ? cut(url) : null });

  // A value in a few words. Runs nothing of the page's: a getter is not asked.
  const words = (value, depth) => {
    if (typeof value === 'string') return depth ? JSON.stringify(value.slice(0, LONG)) : value;
    if (typeof value === 'function') return 'function ' + (typeof value.name === 'string' ? value.name : '');
    if (value === null || typeof value !== 'object') return text(value);
    if (value instanceof Error) return text(value.name) + ': ' + text(value.message);
    if (value instanceof Element) return '<' + value.localName + (value.id ? '#' + text(value.id) : '') + '>';
    const list = Array.isArray(value);
    if (depth > 1) return list ? '[…]' : '{…}';
    const kind = list ? '' : Object.prototype.toString.call(value).slice(8, -1);
    let out = '';
    let shown = 0;
    for (const name of Object.keys(value)) {
      if (shown === 20 || out.length > LONG) { out += ', …'; break; }
      const own = getOwnPropertyDescriptor(value, name);
      const is = own && 'value' in own ? words(own.value, depth + 1) : '…';
      out += (shown++ ? ', ' : '') + (list ? is : name + ': ' + is);
    }
    if (list) return '[' + out + ']';
    return (kind === 'Object' ? '' : kind + ' ') + '{' + out + '}';
  };
  // What a console shows for `args`: `%s` and the like in the first are filled in, a style (`%c`) is left out.
  const sentence = (args) => {
    let next = 0;
    let out = '';
    if (typeof args[0] === 'string') {
      next = 1;
      out = args[0].slice(0, 10 * LONG).replace(/%([sdifoOc%])/g, (all, kind) => {
        if (kind === '%') return '%';
        if (next >= args.length) return all;
        const value = args[next++];
        return kind === 'c' ? '' : words(value, 0);
      });
    }
    for (; next < args.length && out.length <= LONG; next++) out += (out ? ' ' : '') + words(args[next], 0);
    return out;
  };

  let busy = false;
  const quietly = (work) => {
    if (busy) return undefined;
    busy = true;
    try { return work(); } catch (_) { return undefined; } finally { busy = false; }
  };
  const stand = (on, name, handler) => {
    const own = getOwnPropertyDescriptor(on, name);
    if (own && typeof own.value === 'function') defineProperty(on, name, { ...own, value: new Proxy(own.value, { apply: handler }) });
  };

  for (const level of ['log', 'info', 'warn', 'error', 'debug']) {
    stand(console, level, (target, self, args) => {
      quietly(() => line(level, sentence(args)));
      return apply(target, self, args);
    });
  }
  // An address as it is on this site, or whole.
  const short = (url) => {
    const { href, origin } = new Address(url, base());
    return origin === location.origin && origin !== 'null' ? href.slice(origin.length) : href;
  };
  apply(listen, window, ['error', (event) => quietly(() => {
    if (event instanceof ErrorEvent) {
      // An agent's code that doesn't parse as an expression, tried before it is run as statements.
      if (read.trying && event.error instanceof SyntaxError) return;
      line('error', 'Uncaught ' + (event.error instanceof Error ? words(event.error, 0) : text(event.message)));
    } else if (event.target instanceof Element) {
      const from = event.target.currentSrc || event.target.src || event.target.href;
      if (from) line('error', 'Failed to load resource', short(text(from)));
    }
  }), true]);
  apply(listen, window, ['unhandledrejection', (event) => quietly(() =>
    line('error', 'Unhandled rejection: ' + words(event.reason, 0)))]);

  const started = (method, url) => keep(requests, { n: number(), at: now(), method: cut(text(method)).toUpperCase(),
    url: cut(new Address(text(url), base()).href), status: null, error: null, ms: null });
  const ended = (entry, status, error) => {
    entry.n = number();
    entry.ms = now() - entry.at;
    entry.status = status || null;
    entry.error = error ? cut(error) : null;
    const failed = 'Failed to load resource';
    if (status >= 400) line('error', `${failed} (${status}) ${entry.method}`, short(entry.url));
    else if (error) line('error', `${failed} ${entry.method}`, short(entry.url));
  };

  stand(window, 'fetch', (target, self, args) => {
    const entry = quietly(() => {
      const [what, how] = args;
      const request = what instanceof Request ? what : null;
      return started((how && how.method) || (request && request.method) || 'GET', request ? request.url : what);
    });
    const answer = apply(target, self, args);
    if (!entry) return answer;
    // The page has this one, so a refusal nobody hears is still told as one.
    return apply(then, answer, [
      (response) => { quietly(() => ended(entry, response.status)); return response; },
      (error) => { quietly(() => ended(entry, 0, words(error, 0))); throw error; },
    ]);
  });

  const asked = new WeakMap();
  stand(XMLHttpRequest.prototype, 'open', (target, self, args) => {
    quietly(() => apply(set, asked, [self, { method: args[0], url: args[1] }]));
    return apply(target, self, args);
  });
  stand(XMLHttpRequest.prototype, 'send', (target, self, args) => {
    quietly(() => {
      const { method, url } = apply(get, asked, [self]);
      const entry = started(method, url);
      let why = '';
      for (const type of ['error', 'timeout', 'abort']) apply(listen, self, [type, () => { why = type; }, { once: true }]);
      apply(listen, self, ['loadend', () => quietly(() => ended(entry, self.status, why)), { once: true }]);
    });
    return apply(target, self, args);
  });

  const after = (list, n) => {
    const out = [];
    for (let i = 0; i < list.length; i++) if (list[i].n > n) out[out.length] = list[i];
    return out;
  };
  const read = (n) => ({ last, console: after(lines, n), requests: after(requests, n) });
  // Set by fuxx while an agent's code is tried (`scripts::eval_tries_js`).
  read.trying = false;
  defineProperty(window, key, { value: read });
})()
