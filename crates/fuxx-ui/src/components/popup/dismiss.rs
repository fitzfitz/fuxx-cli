//! When a popup closes: a press on the window-wide catcher under it (`backdrop`), or a press
//! outside it but not on its exceptions (`outside`, for the popups that keep the window live
//! around them); never while it is busy. `ClosedAt` keeps the press that closed it from
//! opening it again.

use std::rc::Rc;

use gpui::{
    App, Bounds, Div, ElementId, InteractiveElement, MouseButton, MouseDownEvent, Pixels,
    PlatformInput, Point, Stateful, Styled, Window, div,
};

/// The buttons whose press on the backdrop closes the popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buttons {
    Left,
    LeftAndRight,
}

/// What a press on the backdrop does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Ignore,
    Close,
    /// Close, then send the press again to what is under it once the popup is gone (a right
    /// click elsewhere opens that place's own menu).
    CloseAndResend,
}

/// What a `button` press on a backdrop closing on `buttons` does (`resend_right`: a right press
/// goes on to what is under it).
pub fn on_press(buttons: Buttons, resend_right: bool, button: MouseButton) -> Press {
    match (buttons, button) {
        (_, MouseButton::Left) => Press::Close,
        (Buttons::LeftAndRight, MouseButton::Right) if resend_right => Press::CloseAndResend,
        (Buttons::LeftAndRight, MouseButton::Right) => Press::Close,
        _ => Press::Ignore,
    }
}

/// `press`, unless the popup is `busy` (working on what was picked): then nothing closes it.
pub fn closes_unless_busy(busy: bool, press: Press) -> Press {
    if busy { Press::Ignore } else { press }
}

/// Whether a press at `at` is outside every exception (the popup's own button, a panel beside it).
pub fn outside(at: Point<Pixels>, except: &[Option<Bounds<Pixels>>]) -> bool {
    !except.iter().flatten().any(|b| b.contains(&at))
}

/// The window-wide catcher under a popup: it takes the window's presses (nothing under it gets
/// them) and closes the popup on `buttons`. The caller adds the popup as its child
/// (`placed`), and stops its own presses there.
pub fn backdrop(
    id: impl Into<ElementId>,
    buttons: Buttons,
    resend_right: bool,
    close: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let close = Rc::new(close);
    let on = |button: MouseButton| {
        let close = close.clone();
        move |e: &MouseDownEvent, window: &mut Window, cx: &mut App| match on_press(
            buttons,
            resend_right,
            button,
        ) {
            Press::Ignore => {}
            Press::Close => close(e, window, cx),
            Press::CloseAndResend => {
                close(e, window, cx);
                resend_after_frames(e.clone(), window);
            }
        }
    };
    let catcher = div()
        .id(id)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .on_mouse_down(MouseButton::Left, on(MouseButton::Left));
    match buttons {
        Buttons::Left => catcher,
        Buttons::LeftAndRight => catcher.on_mouse_down(MouseButton::Right, on(MouseButton::Right)),
    }
}

/// Send `press` again once the window has been drawn without the popup's backdrop (two frames:
/// the next one draws it, the one after hit-tests against that drawing).
fn resend_after_frames(press: MouseDownEvent, window: &mut Window) {
    window.on_next_frame(move |window, _| {
        window.on_next_frame(move |window, cx| {
            window.dispatch_event(PlatformInput::MouseDown(press), cx);
        });
    });
}

/// The press that last closed a popup from outside it: a click on the popup's own button that
/// closed it must not open it again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClosedAt(Option<Point<Pixels>>);

impl ClosedAt {
    /// A press at `at` just closed the popup.
    pub fn stamp(&mut self, at: Point<Pixels>) {
        self.0 = Some(at);
    }

    /// Whether `pressed` (none for a key) is the press that just closed it; asking forgets it.
    pub fn just_closed(&mut self, pressed: Option<Point<Pixels>>) -> bool {
        let closed = self.0.take();
        pressed.is_some() && closed == pressed
    }
}

#[cfg(test)]
#[path = "dismiss_tests.rs"]
mod tests;
