// Run in fuxx's world: the script at `url`, by `fuxxRead` where the engine has it, else as the page's own network rules let
// it be read, and its source map without the
// sources' text. Kept for as long as the page is. The body of an async function whose parameter is `url`.
const MOST = 20 * 1024 * 1024;
const LONGEST = 8000;
const kept = globalThis.fuxxScripts || (globalThis.fuxxScripts = new Map());

const read = async (address) => {
  const stop = new AbortController();
  const late = setTimeout(() => stop.abort(), LONGEST);
  const tooLate = new Promise((done) => stop.signal.addEventListener('abort', () => done(null)));
  try {
    if (globalThis.fuxxRead) {
      const text = await Promise.race([globalThis.fuxxRead(address), tooLate]);
      return text !== null && text.length > MOST ? null : text;
    }
    const answer = await fetch(address, { credentials: 'same-origin', signal: stop.signal });
    if (!answer.ok || Number(answer.headers.get('content-length')) > MOST) return null;
    const text = await answer.text();
    return text.length > MOST ? null : text;
  } catch (_) {
    return null;
  } finally {
    clearTimeout(late);
  }
};
const lean = (map) => {
  delete map.sourcesContent;
  for (const section of map.sections || []) if (section.map) lean(section.map);
  return map;
};
const look = async () => {
  const script = await read(url);
  if (script === null) return { served: false, file: null, map: null };
  // Where a development build says a module's file is: only when the script is that one module.
  const files = new Set(Array.from(script.matchAll(/\b_jsxFileName\s*=\s*("(?:[^"\\\n]|\\.)*")/g), (m) => m[1]));
  let file = null;
  if (files.size === 1) try { file = JSON.parse([...files][0]); } catch (_) {}
  let map = null;
  const NAMED = 'sourceMappingURL=';
  const at = script.lastIndexOf(NAMED);
  if (at >= 0) {
    const name = script.slice(at + NAMED.length).split(/[\s'"`*]/, 1)[0];
    try {
      const text = name && await read(new URL(name, url).href);
      if (text) map = JSON.stringify(lean(JSON.parse(text.replace(/^\)\]\}[^\n]*\n/, ''))));
    } catch (_) {}
  }
  return { served: true, file, map };
};
if (!kept.has(url)) kept.set(url, look());
return kept.get(url);
