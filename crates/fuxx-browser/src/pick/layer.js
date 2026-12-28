  // What fuxx's own calls do with it (the last of the layer's parts).
  globalThis.fuxxLayer = {
    pick(next) { told(next); picker.start(); sync(); },
    stop() { closeCard(); picker.stop(); sync(); },
    told(next) { told(next); draw(); },
    where(found) { where = found; draw(); },
    // The comments this page has now; `close`: what the open card was for is done.
    kept(next, list, close) {
      told(next);
      if (close && card) {
        card = null;
        endCard();
        if (pick) clear();
      }
      keep(list);
    },
    // Why what the card was pressed for wasn't done.
    says(why) {
      if (!card) return;
      card.busy = false;
      says.textContent = why;
      showCard();
    },
    hide,
    // What the self-test can't see from outside.
    state() {
      const middles = {};
      for (const e of buttons.keys()) {
        const { x, y, width, height } = rectOf(e);
        if (width) middles[e.textContent] = [x + width / 2, y + height / 2];
      }
      return { picking: picker.on, hiding, kept: kept.length, buttons: middles, card: card && { words: words.value,
        says: says.textContent, intent: card.intent, to: toName.textContent } };
    },
  };
