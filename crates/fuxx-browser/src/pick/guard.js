// Put into every page before its own scripts, in fuxx's world: the listeners that hear the mouse and the keyboard before
// the page does. While nothing is being picked they do nothing. While something is (`on` is set, by overlay.js), what a
// person does goes to `on` alone and the page hears none of it; what a script makes up isn't theirs, and passes.
(() => {
  if (globalThis.fuxxGuard) return;
  const HEARD = ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'pointerover', 'pointerout',
    'pointerenter', 'pointerleave', 'pointerrawupdate', 'gotpointercapture', 'lostpointercapture', 'mousedown',
    'mousemove', 'mouseup', 'mouseover', 'mouseout', 'mouseenter', 'mouseleave', 'click', 'dblclick', 'auxclick',
    'contextmenu', 'selectstart', 'dragstart', 'touchstart', 'touchmove', 'touchend', 'touchcancel',
    'webkitmouseforcewillbegin', 'webkitmouseforcedown', 'webkitmouseforceup', 'webkitmouseforcechanged',
    'keydown', 'keypress', 'keyup', 'beforeinput', 'input', 'change', 'paste', 'cut',
    'focus', 'blur', 'focusin', 'focusout'];
  const guard = {
    // Told each event; true: what the browser does with it by itself may happen.
    on: null,
    // Again after `document.open()`, which takes a window's listeners away.
    install() {
      for (const type of HEARD) addEventListener(type, hear, { capture: true, passive: false });
    },
  };
  const hear = (event) => {
    if (!guard.on || !event.isTrusted) return;
    event.stopImmediatePropagation();
    if (!guard.on(event) && event.cancelable) event.preventDefault();
  };
  guard.install();
  globalThis.fuxxGuard = guard;
})()
