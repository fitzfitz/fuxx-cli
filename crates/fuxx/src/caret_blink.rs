//! A text field's caret blinking (the 2026-11-24 chores: "just usual blinking like its text
//! input"): solid for `FLIP` after any typing or caret move, then off and on every `FLIP`,
//! solid again (and no more timers) once `IDLE_STOP` has passed without input. Not focused: no
//! caret. In the background, or with the cursor-glow setting off: solid, no timer. Pure: the
//! field asks `next_flip` how long to sleep, then redraws once. `Blinker` is a field's whole
//! blink as it renders (the one-line box's, and since chore 28 the commit box's), `drive` its
//! one timer, which redraws only that field.

use std::time::{Duration, Instant};

/// Each on or off stretch.
pub const FLIP: Duration = Duration::from_millis(500);
/// After this long without input the caret stays solid and the timer stops.
pub const IDLE_STOP: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaretBlink {
    /// The last typing or caret move.
    pub last_input: Instant,
    pub focused: bool,
    /// The window is in front.
    pub window_active: bool,
    /// The cursor-glow setting (off: a solid caret).
    pub enabled: bool,
}

impl CaretBlink {
    pub fn new(now: Instant) -> Self {
        Self {
            last_input: now,
            focused: false,
            window_active: true,
            enabled: true,
        }
    }

    /// The caret is drawn `now`.
    pub fn shown(&self, now: Instant) -> bool {
        if !self.focused {
            return false;
        }
        match self.blinking_for(now) {
            Some(since) => (since.as_millis() / FLIP.as_millis()).is_multiple_of(2),
            None => true,
        }
    }

    /// How long until the caret next flips; none when it never will again (unfocused, solid,
    /// or idle past `IDLE_STOP`).
    pub fn next_flip(&self, now: Instant) -> Option<Duration> {
        let since = self.blinking_for(now)?;
        let into = Duration::from_millis((since.as_millis() % FLIP.as_millis()) as u64);
        Some((FLIP - into).min(IDLE_STOP - since))
    }

    /// How long since the last input, while the caret blinks (focused, in front, on, and not
    /// yet idle past `IDLE_STOP`).
    fn blinking_for(&self, now: Instant) -> Option<Duration> {
        let since = now.saturating_duration_since(self.last_input);
        (self.focused && self.window_active && self.enabled && since < IDLE_STOP).then_some(since)
    }
}

/// A field's blink across its renders (chore 28: shared by `NameInput` and `Composer`'s plain
/// caret): what it last saw, whether the caret is drawn, and whether a timer waits.
#[derive(Clone, Copy, Debug)]
pub struct Blinker {
    blink: CaretBlink,
    seen: u64,
    on: bool,
    waiting: bool,
}

impl Blinker {
    pub fn new(now: Instant) -> Self {
        Self {
            blink: CaretBlink::new(now),
            seen: 0,
            on: true,
            waiting: false,
        }
    }

    /// This render's caret: `seen` (a hash of its text, caret and focus; a change restarts the
    /// blink solid), its focus, the window in front, the setting on. Some: start one timer for
    /// that long (`drive`), none while one waits or when the caret won't flip again.
    pub fn update(
        &mut self,
        seen: u64,
        focused: bool,
        window_active: bool,
        enabled: bool,
        now: Instant,
    ) -> Option<Duration> {
        if seen != self.seen {
            self.seen = seen;
            self.blink.last_input = now;
            self.waiting = false;
        }
        self.blink.focused = focused;
        self.blink.window_active = window_active;
        self.blink.enabled = enabled;
        self.on = self.blink.shown(now);
        if self.waiting {
            return None;
        }
        let wait = self.blink.next_flip(now)?;
        self.waiting = true;
        Some(wait)
    }

    /// The caret is drawn.
    pub fn on(&self) -> bool {
        self.on
    }

    /// The timer `update` asked for has ended.
    pub fn timer_done(&mut self) {
        self.waiting = false;
    }
}

/// The hash `Blinker::update` compares: anything whose change restarts the blink.
pub fn seen_of(parts: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

/// One timer for `wait`, then the field (`blinker` finds its `Blinker`) is redrawn, alone.
pub fn drive<T: 'static>(
    cx: &mut gpui::Context<T>,
    wait: Duration,
    blinker: fn(&mut T) -> &mut Blinker,
) -> gpui::Task<()> {
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(wait).await;
        this.update(cx, |this, cx| {
            blinker(this).timer_done();
            cx.notify();
        })
        .ok();
    })
}

#[cfg(test)]
#[path = "caret_blink_tests.rs"]
mod tests;
