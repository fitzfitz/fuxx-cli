//! A Chromium page in its tab: its newest picture, drawn by GPUI like everything else of fuxx's (so a menu over it is over
//! it), and a person's mouse in it. Its keys are in `view/typing.rs`, its lists to choose from in `menu`.
//! Must not: hold what the page is, or talk to Chrome but through its `ChromiumPage`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{
    AnyElement, App, Bounds, Context, CursorStyle, DispatchPhase, ElementInputHandler,
    EventEmitter, FocusHandle, Hitbox, HitboxBehavior, IntoElement, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, ScrollWheelEvent,
    Subscription, Task, Window, canvas, div, point, prelude::*, px, size,
};

use fuxx_browser::cdp::hands::Told;
use fuxx_browser::cdp::input::{Fit, Mouse, mouse};
use fuxx_browser::pick::PageRect;
use fuxx_ui::platform::reduce_motion::WindowVisible;
use fuxx_ui::theme::ActiveTheme;

use super::ChromiumPage;
use super::decode::Picture;
use super::keys::mods;
use super::menu::Menu;
use super::page::Comes;

mod typing;

/// A turn of a wheel that says lines, not points.
const LINE: Pixels = px(20.0);

/// What is on screen.
struct Drawn {
    picture: Picture,
    /// The page's size in it, in CSS pixels.
    size: (f64, f64),
    /// How large one of those is on the page's screen.
    scale: f64,
}

/// The page was pressed: its tab is the one a person is in now.
pub struct PageClicked;

impl EventEmitter<PageClicked> for PageView {}

pub struct PageView {
    page: Rc<ChromiumPage>,
    /// The tab's: the page has the keyboard while this has.
    focus: FocusHandle,
    drawn: Rc<RefCell<Option<Drawn>>>,
    /// Where the tab has it, and where the page is in that.
    place: Rc<Cell<(Bounds<Pixels>, Fit)>>,
    pointer: CursorStyle,
    /// The button that is held, and how many presses that makes.
    pressed: Option<(u8, u32)>,
    /// Where the page is written in, while a field of its has the keyboard.
    field: Option<PageRect>,
    /// What an input method shows and hasn't settled on.
    marked: Option<String>,
    held: Modifiers,
    /// Used in the Mac's clipboard's place: a self-test leaves the person's alone.
    aside: Option<Rc<RefCell<String>>>,
    menu: Option<Menu>,
    /// The press that closed the menu isn't the page's.
    shut_by: Option<Point<Pixels>>,
    _comes: Task<()>,
    _seen: Subscription,
}

impl PageView {
    pub fn new(page: Rc<ChromiumPage>, focus: FocusHandle, cx: &mut Context<Self>) -> Self {
        let (drawer, mut comes) = mpsc::unbounded();
        page.drawn_by(drawer);
        let comes = cx.spawn(async move |this, cx| {
            while let Some(comes) = comes.next().await {
                if this.update(cx, |this, cx| this.comes(comes, cx)).is_err() {
                    return;
                }
            }
        });
        let sees = |page: &ChromiumPage, cx: &App| {
            page.window_is_seen(cx.try_global::<WindowVisible>().is_none_or(|w| w.visible));
        };
        sees(&page, cx);
        let seen = cx.observe_global::<WindowVisible>(move |this, cx| sees(&this.page, cx));
        Self {
            page,
            focus,
            drawn: Rc::default(),
            place: Rc::default(),
            pointer: CursorStyle::Arrow,
            pressed: None,
            field: None,
            marked: None,
            held: Modifiers::none(),
            aside: None,
            menu: None,
            shut_by: None,
            _comes: comes,
            _seen: seen,
        }
    }

    /// Whose view it is.
    pub fn page(&self) -> &Rc<ChromiumPage> {
        &self.page
    }

    /// Copy to `aside` and paste from it, not the Mac's clipboard (a self-test).
    pub fn keeps_clipboard(&mut self, aside: Rc<RefCell<String>>) {
        self.aside = Some(aside);
    }

    /// How the page was last drawn (a self-test waits for it).
    pub fn fit(&self) -> Fit {
        self.place.get().1
    }

    /// Whether a list of the page's is open to choose from.
    pub fn is_choosing(&self) -> bool {
        self.menu.is_some()
    }

    fn comes(&mut self, comes: Comes, cx: &mut Context<Self>) {
        match comes {
            Comes::Picture => {}
            Comes::Told(Told::Pointer(name)) => self.pointer = shape(&name),
            Comes::Told(Told::Field(at)) => self.field = at,
            Comes::Told(Told::Choices(choices)) => self.menu = Some(Menu::new(choices)),
            Comes::Left => {
                (self.field, self.marked, self.menu) = (None, None, None);
                self.pointer = CursorStyle::Arrow;
            }
        }
        cx.notify();
    }

    /// `at` of the window, in the page; none beside it.
    fn in_page(&self, at: Point<Pixels>) -> Option<(f64, f64)> {
        let (bounds, fit) = self.place.get();
        fit.to_page(points(at - bounds.origin))
    }

    /// `at` of the page, in the window.
    fn in_window(&self, at: (f64, f64)) -> Point<Pixels> {
        let (bounds, fit) = self.place.get();
        bounds.origin + spot(fit.to_tab(at))
    }

    fn presses(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        cx.emit(PageClicked);
        if self.shut_by.take() == Some(event.position) {
            return;
        }
        let (Some(at), Some(button)) = (self.in_page(event.position), number(event.button)) else {
            return;
        };
        let clicks = event.click_count as u32;
        self.pressed = Some((button, clicks));
        let held = mods(event.modifiers);
        self.page
            .input(mouse(Mouse::Down, at, Some(button), clicks, held));
    }

    fn lets_go(&mut self, event: &MouseUpEvent) {
        let button = number(event.button);
        let Some((button, clicks)) = self.pressed.take_if(|(b, _)| Some(*b) == button) else {
            return;
        };
        let (bounds, fit) = self.place.get();
        let at = fit.toward(points(event.position - bounds.origin));
        let held = mods(event.modifiers);
        self.page
            .input(mouse(Mouse::Up, at, Some(button), clicks, held));
    }

    fn moves(&mut self, event: &MouseMoveEvent) {
        let button = self.pressed.map(|(button, _)| button);
        let (bounds, fit) = self.place.get();
        let at = match button {
            // A drag goes on beside the page.
            Some(_) => Some(fit.toward(points(event.position - bounds.origin))),
            None => self.in_page(event.position),
        };
        if let Some(at) = at {
            let held = mods(event.modifiers);
            self.page.input(mouse(Mouse::Move, at, button, 0, held));
        }
    }

    fn turns(&mut self, event: &ScrollWheelEvent) {
        let Some(at) = self.in_page(event.position) else {
            return;
        };
        let by = points(event.delta.pixel_delta(LINE));
        let (dx, dy) = self.place.get().1.by_page((-by.0, -by.1));
        if (dx, dy) != (0.0, 0.0) {
            let held = mods(event.modifiers);
            self.page
                .input(mouse(Mouse::Wheel { dx, dy }, at, None, 0, held));
        }
    }

    /// The menu is done with: `option` is chosen, or nothing.
    fn closes_menu(&mut self, option: Option<usize>, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu.take() {
            self.page.chooses(option, menu.choices.world);
            cx.notify();
        }
    }

    fn menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let list = menu.choices.at;
        let under = self.in_window((list.x, list.y + list.height)) + point(px(0.0), px(2.0));
        let width = self.in_window((list.x + list.width, list.y)).x - under.x;
        let this = cx.entity();
        let pick = move |option: Option<usize>, window: &mut Window, cx: &mut App| {
            let at = window.mouse_position();
            this.update(cx, |this, cx| {
                this.shut_by = option.is_none().then_some(at);
                this.closes_menu(option, cx);
            });
        };
        Some(menu.draw(under, width, cx.theme().ui(), pick))
    }

    /// Draw the newest picture there is, where it belongs in `bounds`.
    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        if let Some((picture, size, scale)) = self.page.draws() {
            self.drawn.replace(Some(Drawn {
                picture,
                size,
                scale,
            }));
        }
        let drawn = self.drawn.borrow();
        let Some(drawn) = &*drawn else { return };
        let fit = Fit {
            shown: points(point(bounds.size.width, bounds.size.height)),
            page: drawn.size,
            zoom: self.page.zoomed() * drawn.scale,
        };
        self.place.set((bounds, fit));
        let (corner, (width, height)) = fit.place();
        let large = size(px(width as f32), px(height as f32));
        let part = Bounds::new(bounds.origin + spot(corner), large);
        window.paint_surface(part, drawn.picture.0.clone());
    }
}

/// The mouse over `hitbox`, until the next frame.
fn hear_the_mouse(view: &gpui::Entity<PageView>, hitbox: &Hitbox, window: &mut Window) {
    let (this, over) = (view.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && over.is_hovered(window) {
            this.update(cx, |this, cx| this.presses(event, cx));
        }
    });
    let this = view.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble {
            this.update(cx, |this, _| this.lets_go(event));
        }
    });
    let (this, over) = (view.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        let hovered = over.is_hovered(window);
        this.update(cx, |this, _| {
            if phase == DispatchPhase::Bubble && (hovered || this.pressed.is_some()) {
                this.moves(event);
            }
        });
    });
    let (this, over) = (view.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && over.should_handle_scroll(window) {
            this.update(cx, |this, _| this.turns(event));
            cx.stop_propagation();
        }
    });
}

impl Render for PageView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let page = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, cx| {
                let (focus, pointer) = {
                    let view = this.read(cx);
                    view.paint(bounds, window);
                    (view.focus.clone(), view.pointer)
                };
                window.set_cursor_style(pointer, &hitbox);
                window.handle_input(&focus, ElementInputHandler::new(bounds, this.clone()), cx);
                hear_the_mouse(&this, &hitbox, window);
            },
        );
        div()
            .size_full()
            .child(page.size_full())
            .children(self.menu(cx))
    }
}

fn points(at: Point<Pixels>) -> (f64, f64) {
    (f64::from(f32::from(at.x)), f64::from(f32::from(at.y)))
}

fn spot(at: (f64, f64)) -> Point<Pixels> {
    point(px(at.0 as f32), px(at.1 as f32))
}

/// `button` as DevTools counts them.
fn number(button: MouseButton) -> Option<u8> {
    match button {
        MouseButton::Left => Some(0),
        MouseButton::Right => Some(1),
        MouseButton::Middle => Some(2),
        MouseButton::Navigate(_) => None,
    }
}

/// The pointer CSS calls `name`.
fn shape(name: &str) -> CursorStyle {
    match name {
        "pointer" => CursorStyle::PointingHand,
        "text" => CursorStyle::IBeam,
        "vertical-text" => CursorStyle::IBeamCursorForVerticalLayout,
        "crosshair" | "cell" => CursorStyle::Crosshair,
        "grab" | "move" | "all-scroll" => CursorStyle::OpenHand,
        "grabbing" => CursorStyle::ClosedHand,
        "not-allowed" | "no-drop" => CursorStyle::OperationNotAllowed,
        "context-menu" => CursorStyle::ContextualMenu,
        "alias" => CursorStyle::DragLink,
        "copy" => CursorStyle::DragCopy,
        "col-resize" => CursorStyle::ResizeColumn,
        "row-resize" => CursorStyle::ResizeRow,
        "ew-resize" => CursorStyle::ResizeLeftRight,
        "ns-resize" => CursorStyle::ResizeUpDown,
        "e-resize" => CursorStyle::ResizeRight,
        "w-resize" => CursorStyle::ResizeLeft,
        "n-resize" => CursorStyle::ResizeUp,
        "s-resize" => CursorStyle::ResizeDown,
        "nwse-resize" | "nw-resize" | "se-resize" => CursorStyle::ResizeUpLeftDownRight,
        "nesw-resize" | "ne-resize" | "sw-resize" => CursorStyle::ResizeUpRightDownLeft,
        _ => CursorStyle::Arrow,
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
