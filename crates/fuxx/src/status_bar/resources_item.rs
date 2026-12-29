//! fuxx's total in the status bar (M11bb): a gauge, its memory and its CPU; a click opens the resources popover. Must not:
//! read processes (`resources_watch` does).

use gpui::{ClickEvent, Context, FontWeight, Window, prelude::*};

use super::left_end::{left_item, left_width};
use super::{SEPARATOR, text_width};
use crate::workspace::Workspace;
use fuxx_term::resources::{Breakdown, cpu_text, memory_text};
use fuxx_ui::icons::Icon;
use fuxx_ui::theme::ActiveTheme;
use fuxx_workspace::status::{Form, Popover, Side, StatusItem, StatusPiece};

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
    vec![
        Form::until(40, left_width(full)),
        Form::until(60, left_width(memory)),
        Form::stays(left_width(0.0)),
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
        let (open, at) = (self.resources.open(), self.resources.gauge_at.clone());
        left_item("status-resources", Icon::Gauge, words, open, at, ui)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.toggle_resources(window, cx);
            }))
            .when(open, |d| {
                let window_h = f32::from(window.viewport_size().height);
                d.child(self.resources_popover(ui, window_h, cx))
            })
    }
}
