// What fuxx's own world in a page on Chromium starts with (Browser 3): the channel fuxx's scripts speak through, under the
// name WebKit gives it, and the page's title, told whenever it changes (Chrome tells nobody of one set after the load), and
// `fuxxRead`, the text of a script the page has or may read (null: it can't be had).
{
  const { fuxxSays: says, fuxxTitled: titled, fuxxReads: reads } = globalThis;
  globalThis.webkit = { messageHandlers: { fuxx: { postMessage: (text) => says(String(text)) } } };
  const asked = new Map();
  let last = 0;
  globalThis.fuxxRead = (address) => {
    const inline = /^data:[^,]*?(;base64)?,(.*)$/s.exec(address);
    if (inline) {
      const plain = inline[1] ? atob(inline[2]) : unescape(inline[2]);
      return Promise.resolve(new TextDecoder().decode(Uint8Array.from(plain, (c) => c.charCodeAt(0))));
    }
    return new Promise((done) => {
      asked.set(++last, done);
      reads(JSON.stringify({ id: last, url: address }));
    });
  };
  globalThis.fuxxHas = (id, text) => {
    const done = asked.get(id);
    asked.delete(id);
    if (done) done(text);
  };
  const watcher = new MutationObserver(() => watch());
  // Only the head's own children and the title: a page's body can change all the time.
  const watch = () => {
    watcher.disconnect();
    if (document.head) watcher.observe(document.head, { childList: true });
    const title = document.querySelector('title');
    if (title) watcher.observe(title, { childList: true, characterData: true, subtree: true });
    titled(document.title);
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', watch, { once: true });
  else watch();
}
