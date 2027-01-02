  // An agent's mark (`mark.rs`): its drawing, made element by element, for a page may refuse markup that is given as text and
  // pictures from elsewhere; or its letters.
  const SVG = 'http://www.w3.org/2000/svg';
  const drawn = ([tag, attributes, children]) => {
    const e = document.createElementNS(SVG, tag);
    for (const [name, value] of Object.entries(attributes)) e.setAttribute(name, value);
    e.append(...children.map(drawn));
    return e;
  };
  const markOf = ({ svg, letters }) => {
    if (svg) return drawn(svg);
    const e = document.createElement('b');
    e.textContent = letters;
    return e;
  };
  const MARK_CSS = `
    svg { display: block; width: 16px; height: 16px; }
    b { font: 700 11px/16px -apple-system, system-ui, sans-serif; color: rgb(var(--light)); }`;
  const colored = (e, { color, light }) => {
    e.style.setProperty('--agent', color);
    e.style.setProperty('--light', light);
  };
  const part = (name, parent) => {
    const e = document.createElement('div');
    e.className = name;
    parent.append(e);
    return e;
  };
