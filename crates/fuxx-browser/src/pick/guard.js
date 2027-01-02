// Put into every page before its own scripts, in fuxx's world: the listeners that hear the mouse and the keyboard before
// the page does. While nothing of fuxx's is over the page they only note when something is typed. While something takes it (`on` is set, by
// stage.js), what a person does goes to `on` alone and the page hears none of it; so does what is done on a comment's
// marker (`host`, `marked`). While the page is kept for an agent (`lock`, set by hold.js) the page hears none of what a
// person does with the mouse and the keys either, but for the wheel. What a script makes up isn't theirs, and passes.
(() => {
  if (globalThis.fuxxGuard) return;
  const HEARD = ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'pointerover', 'pointerout',
    'pointerenter', 'pointerleave', 'pointerrawupdate', 'gotpointercapture', 'lostpointercapture', 'mousedown',
    'mousemove', 'mouseup', 'mouseover', 'mouseout', 'mouseenter', 'mouseleave', 'click', 'dblclick', 'auxclick',
    'contextmenu', 'selectstart', 'dragstart', 'touchstart', 'touchmove', 'touchend', 'touchcancel',
    'webkitmouseforcewillbegin', 'webkitmouseforcedown', 'webkitmouseforceup', 'webkitmouseforcechanged',
    'dragenter', 'dragover', 'dragleave', 'drop', 'keydown', 'keypress', 'keyup', 'beforeinput', 'textInput', 'input',
    'change', 'compositionstart', 'compositionupdate',
    'compositionend', 'paste', 'cut', 'copy', 'select', 'focus', 'blur', 'focusin', 'focusout'];
  const guard = {
    // Told each event; true: what the browser does with it by itself may happen.
    on: null,
    // The markers' element while a page has any, and who hears what is done on it when nothing else takes it all.
    host: null,
    marked: null,
    // Told each event the page doesn't get; true: as `on`.
    lock: null,
    // When the person last typed in this page (`performance.now()`); an agent waits while they do.
    typed: null,
    // Again after `document.open()`, which takes a window's listeners away.
    install() {
      for (const type of HEARD) addEventListener(type, hear, { capture: true, passive: false });
    },
  };
  const TYPING = ['keydown', 'compositionupdate', 'paste'];
  const ONLY_HELD = ['Meta', 'Control', 'Alt', 'Shift', 'CapsLock', 'Fn'];
  // What a person does, and not what comes of it: an agent's own act gives the focus, and changes a box, as trusted events.
  const DONE = /^(pointer(?!leave|enter)|mouse|(dbl|aux)?click|contextmenu|selectstart|drag|drop|touch|webkitmouse|key|paste|cut|composition)/;
  const hear = (event) => {
    const marker = guard.host && event.composedPath().includes(guard.host);
    if (guard.lock && !guard.on && !marker && event.isTrusted && DONE.test(event.type)) {
      event.stopImmediatePropagation();
      if (!guard.lock(event) && event.cancelable) event.preventDefault();
      return;
    }
    if (TYPING.includes(event.type) && event.isTrusted && !event.metaKey && !ONLY_HELD.includes(event.key)) {
      guard.typed = performance.now();
    }
    const to = guard.on || (marker ? guard.marked : null);
    if (!to || !event.isTrusted) return;
    event.stopImmediatePropagation();
    if (!to(event) && event.cancelable) event.preventDefault();
  };
  guard.install();
  globalThis.fuxxGuard = guard;
})()
