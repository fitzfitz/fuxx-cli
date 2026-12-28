  // A comment's card (on stage.js): your words, what you want done, who gets it. The keyboard stays in its text box: Tab
  // goes round its buttons by marking one (`marked`), so nothing of the page's can take the focus out of the card.
  const INTENTS = [['fix', 'Fix'], ['change', 'Change'], ['question', 'Question'], ['approve', 'Approve']];
  const NEW = 'New agent tab';

  const cardBox = make('card', all);
  cardBox.setAttribute('role', 'dialog');
  cardBox.setAttribute('aria-label', 'Comment');
  cardBox.hidden = true;
  const intentRow = make('intents', cardBox);
  const intentButtons = INTENTS.map(([intent, name]) => [intent, button(intentRow, 'intent', name, () => {
    card.intent = intent;
    showCard();
  })]);
  const words = make('words', cardBox, 'textarea');
  words.placeholder = 'Comment';
  words.setAttribute('aria-label', 'Comment');
  words.spellcheck = false;
  const toButton = button(cardBox, 'to', '', () => { card.list = !card.list; showCard(); });
  const toName = make('name', toButton);
  const list = make('list', cardBox);
  const says = make('says', cardBox);
  const cardRow = make('row', cardBox);
  const deleteButton = button(cardRow, 'delete', 'Delete', () => {
    tell('delete');
    card = null;
    endCard();
  });
  const addButton = button(cardRow, 'add', 'Add', () => go('add'));
  const allButton = button(cardRow, 'all-of-them', '', () => go('send-all'));
  const sendButton = button(cardRow, 'main', 'Send', () => go('send'));

  // The one open: its `id`, `number` (none: a new one, on the pick), the page it is on (`url`, and `page` as fuxx names
  // it), its `intent`, who gets it (`to`; null: a new agent tab),
  // whether the `list` of them is open, and whether it is on its way (`busy`).
  let card = null;
  let marked = null;
  // No other card has had it, nor one of the page before.
  let lastId = Date.now();

  const stands = () => card.intent === 'approve' || words.value.trim() !== '';
  const tell = (does) => say('card', { card: card.id, url: card.url, does, number: card.number,
    intent: card.intent, words: words.value.slice(0, 10000), to: card.to });
  const go = (does) => {
    if (card.busy) return;
    card.busy = true;
    says.textContent = '';
    tell(does);
    showCard();
  };

  const showCard = () => {
    const isNew = card.number === null;
    const agents = look.agents;
    // The tab it was for is gone: it says so when it is sent, and stays chosen until then.
    const chosen = agents.find(([id]) => id === card.to);
    if (chosen) card.name = chosen[1];
    for (const [intent, e] of intentButtons) e.classList.toggle('on', intent === card.intent);
    toName.textContent = card.to === null ? NEW : card.name;
    list.hidden = !card.list;
    for (const e of Array.from(list.children)) drop(e);
    if (card.list) {
      for (const [id, name] of [...agents, [null, NEW]]) {
        const e = button(list, id === card.to ? 'on' : '', name, () => {
          card.to = id;
          card.list = false;
          says.textContent = '';
          showCard();
        });
        e.setAttribute('role', 'option');
      }
    }
    const count = kept.length + (isNew && stands() ? 1 : 0);
    addButton.hidden = !isNew;
    deleteButton.hidden = isNew;
    allButton.hidden = kept.length < (isNew ? 1 : 2);
    allButton.textContent = `Send all (${count})`;
    says.hidden = !says.textContent;
    const off = card.busy || !stands();
    for (const e of [addButton, sendButton]) e.classList.toggle('off', off);
    deleteButton.classList.toggle('off', card.busy);
    allButton.classList.toggle('off', card.busy || (!isNew && !stands()));
    if (marked && (!marked.isConnected || marked.hidden)) marked = null;
    for (const e of cardBox.querySelectorAll('.button')) e.classList.toggle('at', e === marked);
    drawCard();
  };
  const rectOfCard = () => {
    if (card.number === null) return pick && !(pick.el && !pick.el.isConnected) ? rectOfPick() : null;
    const comment = kept.find((c) => c.number === card.number);
    return comment ? rectOfPlace(comment) : null;
  };
  // It stays where it was while what it is on is out of sight.
  const drawCard = () => {
    if (!card) return;
    const r = rectOfCard();
    if (!offScreen(r)) card.at = r;
    beside(cardBox, card.at || { x: GAP, y: GAP, width: 0, height: 0 });
  };

  // On the pick (`comment` none), or a kept one.
  const openCard = (comment) => {
    closeCard();
    if (card) return;
    const known = look.agents.find(([id]) => id === look.to);
    lastId += 1;
    card = { id: lastId, url: location.href.slice(0, 8000), page: keptPage, number: comment ? comment.number : null, intent: comment ? comment.intent : 'fix',
      was: comment, to: known ? known[0] : null, name: known ? known[1] : NEW, list: false, busy: false, at: null };
    words.value = comment ? comment.words : '';
    says.textContent = '';
    marked = null;
    cardBox.hidden = false;
    hovered = null;
    sync();
    showCard();
    words.focus({ preventScroll: true });
    words.setSelectionRange(words.value.length, words.value.length);
  };
  const endCard = () => {
    cardBox.hidden = true;
    words.value = '';
    words.blur();
    marked = null;
    sync();
  };
  // What was changed in a kept one stays changed; a new one is let go of. One on its way stays until it is answered,
  // but when the page goes (`anyway`).
  const closeCard = (anyway) => {
    if (!card || (card.busy && !anyway)) return;
    const { was } = card;
    if (!was) tell('closed');
    else if (stands() && (was.words !== words.value || was.intent !== card.intent)) {
      tell('edit');
      kept = kept.map((c) => c.number === was.number ? { ...c, words: words.value, intent: card.intent } : c);
    }
    card = null;
    endCard();
  };
  // A press outside an open card: it closes, unless words nobody has yet would be lost. Whether the press was for that.
  const closesCard = () => {
    if (!card) return false;
    if (card.was || !words.value.trim()) closeCard();
    return true;
  };

  const cardKey = (event) => {
    // An input method's own keys (Esc and Enter end its word).
    if (event.isComposing || event.keyCode === 229) return true;
    const { key } = event;
    if (key === 'Escape') {
      if (card.list) { card.list = false; showCard(); }
      else closeCard();
      return false;
    }
    if (event.metaKey && key === 'Enter') { press(sendButton); return false; }
    if (event.metaKey || event.ctrlKey) return true;
    if (key === 'Tab') {
      const stops = [null, ...Array.from(cardBox.querySelectorAll('.button:not(.off)')).filter((e) => !e.hidden
        && !(e.parentNode && e.parentNode.hidden))];
      const next = stops.indexOf(marked) + (event.shiftKey ? -1 : 1);
      marked = stops[(next + stops.length) % stops.length];
      showCard();
      return false;
    }
    if (marked && (key === 'Enter' || key === ' ')) { press(marked); return false; }
    if (marked) { marked = null; showCard(); }
    return true;
  };
  // A page that takes the focus back (a dialog's focus trap) doesn't get it while the card is open.
  const keepFocus = () => {
    if (card && document.hasFocus() && root.activeElement !== words) words.focus({ preventScroll: true });
  };
