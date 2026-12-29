//! fuxx's total in the status bar (M11bb): a gauge, its memory and its CPU; a click opens the resources popover. Must not:
//! read processes (`resources_watch` does).

use gpui::{
    ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Window, div, prelude::*, px,
};

use super::{SEPARATOR, text_width};
use crate::workspace::Workspace;
use fuxx_term::resources::{Breakdown, cpu_text, memory_text};
use fuxx_ui::components::figures::tabular;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::{ActiveTheme, hsla};
use fuxx_workspace::status::{Form, Popover, Side, StatusItem, StatusPiece};

/// The resources' gauge (M11bb), and the space between it and the total.
pub const RESOURCE_ICON: f32 = 12.0;
pub const RESOURCE_GAP: f32 = 6.0;

/// The resources' total as shown (M11bb).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourcesShown {
    /// The memory and the CPU.
    Full,
    MemoryOnly,
    /// The gauge alone.
    IconOnly,
}

/// The bar's words for fuxx's total in `b` as `shown`: `1.8 GB · 12%` (of the whole Mac), `1.8 GB`, or none (the gauge
/// alone; nothing read yet).
pub fn bar_text<T>(b: Option<&Breakdown<T>>, shown: ResourcesShown) -> Option<String> {
    let b = b?;
    let total = b.total;
    let memory = memory_text(total.footprint);
    match shown {
        ResourcesShown::Full => {
            let cpu = cpu_text(total.cpu, b.cores());
            Some(format!("{memory}{SEPARATOR}{cpu}"))
        }
        ResourcesShown::MemoryOnly => Some(memory),
        ResourcesShown::IconOnly => None,
    }
}

/// The gauge with the whole total (`full` wide), with the memory alone (`memory`), and alone: that always shows.
/// 0 wide: nothing read yet.
pub(super) fn forms(full: f32, memory: f32) -> Vec<Form> {
    let after_gauge = |words: f32| {
        if words > 0.0 {
            RESOURCE_ICON + RESOURCE_GAP + words
        } else {
            RESOURCE_ICON
        }
    };
    vec![
        Form::until(40, after_gauge(full)),
        Form::until(60, after_gauge(memory)),
        Form::stays(RESOURCE_ICON),
    ]
}

/// What each of `forms` shows.
const SHOWN: [ResourcesShown; 3] = [
    ResourcesShown::Full,
    ResourcesShown::MemoryOnly,
    ResourcesShown::IconOnly,
];

pub(super) fn item() -> StatusItem<Workspace> {
    StatusItem {
        piece,
        popover: Some(Popover {
            is_open: |w| w.resources.open(),
            close: |w| w.resources.set_open(false),
        }),
    }
}

fn piece(
    workspace: &mut Workspace,
    window: &mut Window,
    _: &mut Context<Workspace>,
) -> Option<StatusPiece<Workspace>> {
    let read = workspace.resources.shown();
    let words = SHOWN.map(|shown| bar_text(read, shown).unwrap_or_default());
    let wide = |t: &str| text_width(t, FontWeight::NORMAL, true, window);
    Some(StatusPiece {
        side: Side::Left,
        forms: forms(wide(&words[0]), wide(&words[1])),
        draw: Box::new(move |workspace, form, window, cx| {
            let words = Some(words[form].clone()).filter(|w| !w.is_empty());
            workspace.render_gauge(words, window, cx).into_any_element()
        }),
    })
}

impl Workspace {
    /// The gauge and fuxx's total as `words` (none: the gauge alone); a click opens the resources popover.
    fn render_gauge(
        &self,
        words: Option<String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ui = cx.theme().ui();
        div()
            .id("status-resources")
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(RESOURCE_GAP))
            .cursor_pointer()
            .text_color(hsla(ui.text_dim))
            .hover(move |s| s.text_color(hsla(ui.text)))
            .child(icon(Icon::Gauge, px(RESOURCE_ICON), hsla(ui.text_dim)))
            // Where it is: a press on it isn't "outside" the popover.
            .child({
                let at = self.resources.gauge_at.clone();
                gpui::canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .size_full()
            })
            .when_some(words, |d, words| {
                d.child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .font_features(tabular())
                        .child(words),
                )
            })
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.toggle_resources(cx);
            }))
            .when(self.resources.open(), |d| {
                let window_h = f32::from(window.viewport_size().height);
                d.child(self.resources_popover(ui, window_h, cx))
            })
    }
}
