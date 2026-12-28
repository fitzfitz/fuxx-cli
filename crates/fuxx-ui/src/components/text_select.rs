//! Selecting text that is drawn, not typed: an agent tab's chat (chore after M11ar), a Markdown
//! preview. Drag across the pieces (paragraphs, headings, lists, tables, quotes, code), double-click a word,
//! triple-click a paragraph; ⌘C (or Edit → Copy) copies, ⌘A with an empty box selects it all.
//!
//! The text is drawn with GPUI's `StyledText`, which has no selection of its own. Each piece
//! is wrapped in a [`SelectableText`]: it paints the selection's wash behind the text
//! and, once painted, registers its layout in the tab's [`TextSelect`], which the tab's mouse
//! handlers hit-test. A piece is named by a [`Key`] (its chat row, then its order in the row), so
//! a selection holds across frames and across rows scrolled out of sight.
//!
//! A piece's links (wave 3) register with it, so a right-click finds the link under the
//! pointer (`link_at`): `InteractiveText`'s clicks are the left button's only.
//!
//! `Sel`, `selected_text`, `word_at`, `hit`, `nearest`, `wash` and `link_at` are the pure model. Must not: know whose text it is.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, CursorStyle, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId, Pixels, Point, SharedString,
    TextLayout, Window, fill, point, size,
};

/// A piece of chat text: its chat row, then its order among the row's pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    pub row: usize,
    pub piece: usize,
}

/// A place in the chat's text: a piece and a byte index in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub key: Key,
    pub ix: usize,
}

/// A selection: where the drag began (`anchor`) and where it is now (`head`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sel {
    pub anchor: Pos,
    pub head: Pos,
}

impl Sel {
    pub fn new(anchor: Pos, head: Pos) -> Self {
        Self { anchor, head }
    }

    /// Its two ends in reading order.
    pub fn ordered(&self) -> (Pos, Pos) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// The bytes of piece `key` (`len` long) it covers, if any.
    pub fn range_in(&self, key: Key, len: usize) -> Option<Range<usize>> {
        let (start, end) = self.ordered();
        if self.is_empty() || key < start.key || key > end.key {
            return None;
        }
        let from = if key == start.key {
            start.ix.min(len)
        } else {
            0
        };
        let to = if key == end.key { end.ix.min(len) } else { len };
        (from < to).then_some(from..to)
    }
}

/// The selected text, from the pieces in reading order: a row's pieces one per line, rows apart
/// by a blank line (as the chat shows them).
pub fn selected_text(sel: &Sel, pieces: &[(Key, &str)]) -> String {
    let mut out = String::new();
    let mut last_row = None;
    for (key, text) in pieces {
        let Some(r) = sel.range_in(*key, text.len()) else {
            continue;
        };
        let Some(part) = text.get(r) else {
            continue;
        };
        match last_row {
            Some(row) if row == key.row => out.push('\n'),
            Some(_) => out.push_str("\n\n"),
            None => {}
        }
        out.push_str(part);
        last_row = Some(key.row);
    }
    out
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The word around byte `ix` of `text` (letters, digits, `_`); on anything else, that character.
pub fn word_at(text: &str, ix: usize) -> Range<usize> {
    if text.is_empty() {
        return 0..0;
    }
    let mut ix = ix.min(text.len());
    while !text.is_char_boundary(ix) {
        ix -= 1;
    }
    if ix == text.len() {
        // Past the end: the last character.
        ix = text.char_indices().last().map_or(0, |(i, _)| i);
    }
    let here = text[ix..].chars().next().unwrap_or(' ');
    if !is_word(here) {
        return ix..ix + here.len_utf8();
    }
    let start = text[..ix]
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_word(*c))
        .last()
        .map_or(ix, |(i, _)| i);
    let end = text[ix..]
        .char_indices()
        .find(|(_, c)| !is_word(*c))
        .map_or(text.len(), |(i, _)| ix + i);
    start..end
}

/// The piece whose box holds `p`.
pub fn hit(boxes: &[(Key, Bounds<Pixels>)], p: Point<Pixels>) -> Option<usize> {
    boxes.iter().position(|(_, b)| b.contains(&p))
}

/// The piece a drag at `p` reaches: the one holding it, else the one on its line nearest
/// across, else the nearest above or below.
pub fn nearest(boxes: &[(Key, Bounds<Pixels>)], p: Point<Pixels>) -> Option<usize> {
    if let Some(i) = hit(boxes, p) {
        return Some(i);
    }
    let across = |b: &Bounds<Pixels>| {
        if p.x < b.left() {
            b.left() - p.x
        } else if p.x > b.right() {
            p.x - b.right()
        } else {
            Pixels::ZERO
        }
    };
    let on_line = boxes
        .iter()
        .enumerate()
        .filter(|(_, (_, b))| p.y >= b.top() && p.y <= b.bottom())
        .min_by(|(_, (_, a)), (_, (_, b))| across(a).partial_cmp(&across(b)).unwrap())
        .map(|(i, _)| i);
    if on_line.is_some() {
        return on_line;
    }
    let up_down = |b: &Bounds<Pixels>| {
        if p.y < b.top() {
            b.top() - p.y
        } else {
            p.y - b.bottom()
        }
    };
    boxes
        .iter()
        .enumerate()
        .min_by(|(_, (_, a)), (_, (_, b))| up_down(a).partial_cmp(&up_down(b)).unwrap())
        .map(|(i, _)| i)
}

/// The wash's boxes for a selection from `start` to `end` (each a line's top-left, from
/// `TextLayout::position_for_index`) in a piece at `bounds` whose lines are `line` tall: one box
/// on a single line; else the first line to the right edge, the full lines between, the last
/// line from the left edge.
pub fn wash(
    start: Point<Pixels>,
    end: Point<Pixels>,
    line: Pixels,
    bounds: Bounds<Pixels>,
) -> Vec<Bounds<Pixels>> {
    let row = |x0: Pixels, x1: Pixels, y: Pixels| Bounds::new(point(x0, y), size(x1 - x0, line));
    if (end.y - start.y).abs() < line / 2.0 {
        return vec![row(start.x, end.x, start.y)];
    }
    let mut out = vec![row(start.x, bounds.right(), start.y)];
    let mut y = start.y + line;
    while y + line / 2.0 < end.y {
        out.push(row(bounds.left(), bounds.right(), y));
        y += line;
    }
    out.push(row(bounds.left(), end.x, end.y));
    out
}

/// A piece's links: each one's bytes and its address.
pub type Links = Rc<Vec<(Range<usize>, String)>>;

/// The address of the link holding character `ix` (a byte of the laid text), for its tooltip
/// (batch 3, chore 6: hovering a link shows where it goes).
pub fn link_under(links: &[(Range<usize>, String)], ix: usize) -> Option<&str> {
    links
        .iter()
        .find(|(range, _)| range.contains(&ix))
        .map(|(_, url)| url.as_str())
}

/// The address of the link at `pos`, among the pieces' `links` (wave 3: the chat's and the
/// Preview's right-click menu).
pub fn link_at(links: &BTreeMap<Key, Links>, pos: Pos) -> Option<&str> {
    link_under(links.get(&pos.key)?, pos.ix)
}

/// A painted piece: its key, layout, where it was drawn and its links.
struct Painted {
    key: Key,
    layout: TextLayout,
    bounds: Bounds<Pixels>,
    /// The part of `bounds` on screen (cut by what it was painted in, like the turn box): a press
    /// lands only there.
    shown: Bounds<Pixels>,
    links: Option<Links>,
}

/// An agent tab's selection and the chat text painted this frame (shared with what draws it).
#[derive(Default)]
pub struct TextSelect {
    sel: Cell<Option<Sel>>,
    painted: RefCell<Vec<Painted>>,
    /// Every piece's text as last drawn, for a selection reaching rows out of sight.
    texts: RefCell<BTreeMap<Key, SharedString>>,
    /// While building a frame: the row being drawn and its next piece.
    row: Cell<usize>,
    next: Cell<usize>,
    /// The wash's boxes painted this frame (the UI screenshots read them, chore 43).
    #[cfg(feature = "ui-shots")]
    washed: RefCell<Vec<Bounds<Pixels>>>,
}

impl TextSelect {
    pub fn sel(&self) -> Option<Sel> {
        self.sel.get()
    }

    pub fn set(&self, sel: Option<Sel>) {
        self.sel.set(sel);
    }

    /// A new frame: what was painted is forgotten (drawn again, it registers again).
    pub fn begin_frame(&self) {
        self.painted.borrow_mut().clear();
        #[cfg(feature = "ui-shots")]
        self.washed.borrow_mut().clear();
    }

    /// The wash's boxes painted in the last frame.
    #[cfg(feature = "ui-shots")]
    pub fn washed(&self) -> Vec<Bounds<Pixels>> {
        self.washed.borrow().clone()
    }

    /// Row `row` is being drawn: its pieces count from 0, and what it showed before is
    /// forgotten (drawn, it registers again; a reply that shrank leaves nothing stale).
    pub fn begin_row(&self, row: usize) {
        self.row.set(row);
        self.next.set(0);
        self.texts.borrow_mut().retain(|k, _| k.row != row);
    }

    /// The key of the next piece drawn in the current row.
    /// The key the next piece will take (`next_key`), without taking it.
    pub fn peek_key(&self) -> Key {
        Key {
            row: self.row.get(),
            piece: self.next.get(),
        }
    }

    pub fn next_key(&self) -> Key {
        let piece = self.next.get();
        self.next.set(piece + 1);
        Key {
            row: self.row.get(),
            piece,
        }
    }

    /// A row's text changed or went (a new turn, a `/clear`): forget what it showed.
    pub fn forget_from(&self, row: usize) {
        self.texts.borrow_mut().retain(|k, _| k.row < row);
    }

    fn register(
        &self,
        key: Key,
        layout: TextLayout,
        text: SharedString,
        links: Option<Links>,
        mask: Bounds<Pixels>,
    ) {
        let bounds = layout.bounds();
        let shown = bounds.intersect(&mask);
        let mut painted = self.painted.borrow_mut();
        painted.retain(|p| p.key != key);
        painted.push(Painted {
            key,
            layout,
            bounds,
            shown,
            links,
        });
        self.texts.borrow_mut().insert(key, text);
    }

    /// The place under `p`: on text (`exact`, a press), or the nearest text (a drag).
    pub fn pos_at(&self, p: Point<Pixels>, exact: bool) -> Option<Pos> {
        let painted = self.painted.borrow();
        let i = if exact {
            let shown: Vec<(Key, Bounds<Pixels>)> =
                painted.iter().map(|q| (q.key, q.shown)).collect();
            hit(&shown, p)
        } else {
            let boxes: Vec<(Key, Bounds<Pixels>)> =
                painted.iter().map(|q| (q.key, q.bounds)).collect();
            nearest(&boxes, p)
        }?;
        let piece = &painted[i];
        let ix = match piece.layout.index_for_position(p) {
            Ok(ix) | Err(ix) => ix,
        };
        Some(Pos { key: piece.key, ix })
    }

    /// The address of the link right under `p` (on text painted last frame), if any.
    pub fn link_at(&self, p: Point<Pixels>) -> Option<String> {
        let pos = self.pos_at(p, true)?;
        let painted = self.painted.borrow();
        let links: BTreeMap<Key, Links> = painted
            .iter()
            .filter(|q| q.key == pos.key)
            .filter_map(|q| Some((q.key, q.links.clone()?)))
            .collect();
        link_at(&links, pos).map(str::to_string)
    }

    /// The pieces painted last frame and where (for the ui-shots scenes).
    #[cfg(feature = "ui-shots")]
    pub fn painted_boxes(&self) -> Vec<(Key, Bounds<Pixels>)> {
        self.painted
            .borrow()
            .iter()
            .map(|p| (p.key, p.bounds))
            .collect()
    }

    /// The text of the piece at `key`, as last drawn.
    pub fn text_of(&self, key: Key) -> Option<SharedString> {
        self.texts.borrow().get(&key).cloned()
    }

    /// The selected text: every piece drawn so far in reading order (rows between that never
    /// came into sight are left out).
    pub fn copied(&self) -> Option<String> {
        let sel = self.sel.get().filter(|s| !s.is_empty())?;
        let texts = self.texts.borrow();
        let pieces: Vec<(Key, &str)> = texts.iter().map(|(k, t)| (*k, t.as_ref())).collect();
        Some(selected_text(&sel, &pieces)).filter(|t| !t.is_empty())
    }

    /// The whole chat as far as it has been drawn.
    pub fn select_all(&self) {
        let texts = self.texts.borrow();
        if let (Some((first, _)), Some((last, t))) =
            (texts.first_key_value(), texts.last_key_value())
        {
            let sel = Sel::new(
                Pos { key: *first, ix: 0 },
                Pos {
                    key: *last,
                    ix: t.len(),
                },
            );
            drop(texts);
            self.sel.set(Some(sel));
        }
    }
}

/// A piece of chat text that can be selected: `child` draws `text` with `layout` (a
/// `StyledText`'s, maybe inside an `InteractiveText`); this paints the selection's wash under it
/// and registers it once painted.
pub struct SelectableText {
    key: Key,
    text: SharedString,
    layout: TextLayout,
    child: AnyElement,
    state: Rc<TextSelect>,
    wash: Hsla,
    links: Option<Links>,
}

impl SelectableText {
    pub fn new(
        state: Rc<TextSelect>,
        text: SharedString,
        layout: TextLayout,
        child: AnyElement,
        wash: Hsla,
    ) -> Self {
        let key = state.next_key();
        Self {
            key,
            text,
            layout,
            child,
            state,
            wash,
            links: None,
        }
    }

    /// Its links (each one's bytes and address), for the right-click menu.
    pub fn links(mut self, links: Links) -> Self {
        self.links = Some(links);
        self
    }
}

impl IntoElement for SelectableText {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for SelectableText {
    type RequestLayoutState = ();
    /// Its box, for the text cursor (it blocks nothing).
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        self.child.prepaint(window, cx);
        hitbox
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // The text cursor over it; a link's pointer (set as the child paints) still wins.
        window.set_cursor_style(CursorStyle::IBeam, hitbox);
        let range = self
            .state
            .sel()
            .and_then(|s| s.range_in(self.key, self.layout.len()));
        if let Some(r) = range
            && let (Some(a), Some(b)) = (
                self.layout.position_for_index(r.start),
                self.layout.position_for_index(r.end),
            )
        {
            for q in wash(a, b, self.layout.line_height(), self.layout.bounds()) {
                window.paint_quad(fill(q, self.wash));
                #[cfg(feature = "ui-shots")]
                self.state.washed.borrow_mut().push(q);
            }
        }
        self.child.paint(window, cx);
        self.state.register(
            self.key,
            self.layout.clone(),
            self.text.clone(),
            self.links.clone(),
            window.content_mask().bounds,
        );
    }
}

#[cfg(test)]
#[path = "text_select_tests.rs"]
mod tests;
