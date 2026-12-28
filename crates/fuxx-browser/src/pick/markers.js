  // The comments kept on this page (on stage.js): each its number at its element's corner, or where its box was. One whose
  // element isn't on the page any more isn't drawn.
  // Each `{ number, intent, words, place: { at } | { area } }`.
  let kept = [];
  // Whose they are.
  let keptPage = '';
  const markers = new Map();
  const markerLayer = make('markers', all);

  const rectOfPlace = ({ place }) => {
    if (place.area) return inWindow(place.area);
    let el = null;
    try { el = document.querySelector(place.at); } catch (_) {}
    return el && !gone(el) ? rectOf(el) : null;
  };
  const drawMarkers = () => {
    for (const comment of kept) {
      const e = markers.get(comment.number);
      const r = rectOfPlace(comment);
      e.hidden = offScreen(r) || picker.asked;
      if (e.hidden) continue;
      const { width } = e.getBoundingClientRect();
      e.style.left = Math.max(0, Math.min(r.x + r.width - width / 2, innerWidth - width)) + 'px';
      e.style.top = Math.max(0, Math.min(r.y - 10, innerHeight - 20)) + 'px';
      e.classList.toggle('on', !!card && card.number === comment.number);
    }
  };
  const keep = (next) => {
    kept = next;
    const now = new Set(kept.map((c) => c.number));
    for (const [number, e] of markers) if (!now.has(number)) { drop(e); markers.delete(number); }
    for (const { number } of kept) {
      if (markers.has(number)) continue;
      const e = button(markerLayer, 'marker', String(number), () => {
        const comment = kept.find((c) => c.number === number);
        if (comment) openCard(comment);
      });
      e.className = 'marker';
      markers.set(number, e);
    }
    // Its comment was resolved meanwhile.
    if (card && card.was && !now.has(card.number)) { card = null; endCard(); }
    if (card) showCard();
    sync();
  };
