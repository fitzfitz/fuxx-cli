//! What fuxx draws over its panes, told to the web pages there. A page is a native view above GPUI's: it covers what
//! GPUI draws beneath it and takes its clicks. So whatever stands over the panes claims its area here while it is drawn,
//! and each page lets go of the areas over it (`fuxx_browser_ui::webkit`). Nobody lists the popups: `popup::placed`
//! claims for every one of them, a tooltip's box and a panel's surface for themselves, a resize strip its presses.
//!
//! A claim is kept in GPUI's element state, so it lasts as long as its element is drawn (also in a view GPUI draws from
//! its cache) and goes with it. Must not: know what a page is, or what is drawn in an area.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Position, Style, Window, px, relative,
};

/// The corner of a popup whose surface doesn't say its own (`placed`'s fallback): the panels'.
const CORNER: Pixels = px(10.0);

/// What a page gives up in an area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives {
    /// Its drawing and its mouse: something with corners of `radius` is drawn there.
    All { radius: Pixels },
    /// Only its presses: the page is still seen, and still scrolls.
    Presses,
}

/// An area of the window that is fuxx's, over any page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub bounds: Bounds<Pixels>,
    pub gives: Gives,
}

#[derive(Default)]
struct Areas {
    last: u64,
    claimed: Vec<(u64, Area)>,
    watchers: Vec<Weak<dyn Fn()>>,
}

thread_local! {
    /// The UI thread's: fuxx has one window.
    static AREAS: RefCell<Areas> = RefCell::default();
    /// For each `placed` being laid out, whether a surface inside it has claimed its own area.
    static INSIDE: RefCell<Vec<Cell<bool>>> = const { RefCell::new(Vec::new()) };
}

/// The areas claimed now.
pub fn areas() -> Vec<Area> {
    AREAS.with_borrow(|a| a.claimed.iter().map(|(_, area)| *area).collect())
}

/// `changed` runs whenever the areas change, for as long as the caller keeps it.
pub fn watch(changed: &Rc<dyn Fn()>) {
    AREAS.with_borrow_mut(|a| {
        a.watchers.retain(|w| w.strong_count() > 0);
        a.watchers.push(Rc::downgrade(changed));
    });
}

fn tell() {
    // Out of the cell first: a watcher reads the areas.
    let watchers = AREAS.try_with(|a| a.borrow().watchers.clone());
    for changed in watchers
        .unwrap_or_default()
        .iter()
        .filter_map(Weak::upgrade)
    {
        changed();
    }
}

/// An area held; dropped, it is the page's again.
struct Claim {
    key: u64,
    /// Laid out in the frame being drawn, and not painted yet.
    fresh: bool,
}

impl Claim {
    fn new(area: Area) -> Claim {
        let key = AREAS.with_borrow_mut(|a| {
            a.last += 1;
            a.claimed.push((a.last, area));
            a.last
        });
        tell();
        Claim { key, fresh: false }
    }

    fn fresh(mut self, fresh: bool) -> Claim {
        self.fresh = fresh;
        self
    }

    fn move_to(&self, area: Area) {
        let moved = AREAS.with_borrow_mut(|a| {
            let mine = a.claimed.iter_mut().find(|(key, _)| *key == self.key);
            mine.is_some_and(|(_, old)| std::mem::replace(old, area) != area)
        });
        if moved {
            tell();
        }
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        // The thread may be ending, its areas gone already.
        let _ = AREAS.try_with(|a| a.borrow_mut().claimed.retain(|(key, _)| *key != self.key));
        tell();
    }
}

/// The element `id` holds `area` from now on (none: nothing), until it is no longer drawn. Two elements of one id would
/// share one claim, and the page would cover the first: as anything GPUI keeps state for, they need a parent each with
/// an id of its own.
fn hold(id: Option<&GlobalElementId>, area: Option<Area>, window: &mut Window) {
    let Some(id) = id else { return };
    window.with_element_state::<Option<Claim>, _>(id, |held, _| {
        let held = match (held.flatten(), area) {
            (Some(claim), Some(area)) => {
                debug_assert!(!claim.fresh, "two areas over the page share the id {id:?}");
                claim.move_to(area);
                Some(claim)
            }
            (None, Some(area)) => Some(Claim::new(area)),
            (_, None) => None,
        };
        ((), held.map(|claim| Claim::fresh(claim, true)))
    });
}

/// The frame's areas are all known once it is painted: the next one may move the element's.
fn painted(id: Option<&GlobalElementId>, window: &mut Window) {
    let Some(id) = id else { return };
    window.with_element_state::<Option<Claim>, _>(id, |held, _| {
        ((), held.flatten().map(|claim| Claim::fresh(claim, false)))
    });
}

/// What a `Mark` claims.
#[derive(Clone, Copy)]
enum Claims {
    Surface { radius: Pixels, border: Pixels },
    Strip,
}

/// An unseen child that claims its parent's area.
pub struct Mark(Claims);

/// A popup's surface (its parent), with corners of `radius` and an edge `border` wide.
pub fn surface(radius: Pixels, border: Pixels) -> Mark {
    Mark(Claims::Surface { radius, border })
}

/// A strip (its parent) whose presses are fuxx's though the page shows through it: a divider's.
pub fn strip() -> Mark {
    Mark(Claims::Strip)
}

impl IntoElement for Mark {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Mark {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::Name(
            match self.0 {
                Claims::Surface { .. } => "over-page-surface",
                Claims::Strip => "over-page-strip",
            }
            .into(),
        ))
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        style.inset.top = px(0.0).into();
        style.inset.left = px(0.0).into();
        style.size.width = relative(1.0).into();
        style.size.height = relative(1.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        let area = match self.0 {
            Claims::Surface { radius, border } => {
                INSIDE.with_borrow(|inside| {
                    if let Some(own) = inside.last() {
                        own.set(true);
                    }
                });
                Area {
                    // An absolute child fills its parent inside the edge.
                    bounds: bounds.dilate(border),
                    gives: Gives::All { radius },
                }
            }
            Claims::Strip => Area {
                bounds,
                gives: Gives::Presses,
            },
        };
        hold(id, Some(area), window);
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        painted(id, window);
    }
}

/// `content`, whose area is claimed whole unless surfaces in it claim their own (`popup::placed`).
pub(super) struct Claimed {
    id: ElementId,
    content: AnyElement,
}

impl Claimed {
    pub(super) fn new(id: ElementId, content: AnyElement) -> Claimed {
        Claimed { id, content }
    }
}

impl IntoElement for Claimed {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Claimed {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.content.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        INSIDE.with_borrow_mut(|inside| inside.push(Cell::new(false)));
        self.content.prepaint(window, cx);
        let own = INSIDE.with_borrow_mut(Vec::pop).is_some_and(|c| c.get());
        let whole = Area {
            bounds,
            gives: Gives::All { radius: CORNER },
        };
        hold(id, (!own).then_some(whole), window);
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.paint(window, cx);
        painted(id, window);
    }
}

#[cfg(test)]
#[path = "over_page_tests.rs"]
mod tests;
