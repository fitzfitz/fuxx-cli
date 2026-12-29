//! The resources popover (M11bb, redrawn in M11bo): over the status bar, its left edge on the gauge's. Two views in one
//! frame. Resources: CPU and memory as gauges (a click sorts by one), then the workspaces' tabs, opened to their programs,
//! the quiet ones folded away, fuxx itself last; Sleep on a finished agent's row. Closes on a second click on the gauge,
//! Esc, or a press outside. Must not: read processes, or work out what a row says (`resources_rows`).

use fuxx_term::resources::{Breakdown, Cost, Program, cpu_text, memory_text};
use fuxx_term::status::Status;
use fuxx_ui::components::popup;
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use fuxx_workspace::model::TabId;
use fuxx_workspace::status::{Gauge, row_cells};
use gpui::{
    AnyElement, App, ClickEvent, Context, MouseDownEvent, SharedString, Window, div, prelude::*, px,
};

use super::network_state::View;
use super::owners::go_to;
use super::popover::{
    Block, Figures, Fold, Frame, SmallRow, Sort, TabRow, Title, Whose, above_bar, figures, fold,
    frame, lift, note, padded, pips, quiet_line, small_row, tab_block, title,
};
use super::resources_gauges::memory_gauge;
use super::resources_rows::{Read, Space, Standing, TabLine, Tree, tree};
use crate::workspace::Workspace;

/// The foot while a browser tab is open (its pages aren't fuxx's processes).
const FOOT: &str =
    "Web pages in browser tabs run in macOS's own processes, so they count as other apps.";
/// The CPU's and the memory's columns.
const WIDTHS: [f32; 2] = [40.0, 62.0];
/// A tab's cells' height, and a program's.
const TAB_PIP: f32 = 14.0;
const PROGRAM_PIP: f32 = 10.0;
/// A program's processes named on hover.
const NAMED: usize = 12;

/// What the Resources view draws every row with.
struct Look {
    ui: UiColors,
    sort: Sort,
    cores: u32,
    memory: Gauge,
}

impl Look {
    fn cost(&self, id: impl Into<SharedString>, cost: &Cost, strong: bool) -> AnyElement {
        let cores = f64::from(cost.cpu) / 100.0;
        let tip = format!(
            "{cores:.1} of {} cores ({:.1}% in Activity Monitor)",
            self.cores, cost.cpu
        );
        let f = Figures {
            id: id.into().into(),
            text: [cpu_text(cost.cpu, self.cores), memory_text(cost.footprint)],
            widths: WIDTHS,
            sort: self.sort,
            strong,
            tip: Some(tip),
        };
        figures(f, self.ui)
    }

    /// `cost` in the chosen gauge's cells; none under a tenth of one.
    fn cells(
        &self,
        cost: &Cost,
        color: alacritty_terminal::vte::ansi::Rgb,
        tall: f32,
    ) -> Option<AnyElement> {
        let full = match self.sort {
            Sort::First => row_cells(f64::from(cost.cpu), 100.0),
            Sort::Second => row_cells(cost.footprint as f64, self.memory.step),
        };
        (!full.is_empty()).then(|| pips(&full, color, tall).into_any_element())
    }
}

impl Workspace {
    /// The popover, drawn under the gauge's element (anchored above it). `window_h`: the window's
    /// height, for its 60% cap.
    pub(crate) fn resources_popover(
        &self,
        ui: UiColors,
        window_h: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let browsers = self.model.workspaces().iter().any(|w| {
            let tabs = self.model.tabs_of(w.id).into_iter();
            tabs.filter_map(|t| self.model.tab(t))
                .any(|t| fuxx_browser_ui::tab::is_browser(t.data.as_ref()))
        });
        let mut f = Frame {
            id: "resources-popover",
            title: self.view_switch(ui, cx).into_any_element(),
            beside: None,
            gauges: None,
            list: Vec::new(),
            foot: None,
        };
        match (self.resources.shown(), self.resources.network.view) {
            (None, _) => f.list = vec![note("Reading\u{2026}", ui)],
            (Some(b), View::Network) => f.list = self.network_rows(b, browsers, ui, cx),
            (Some(b), View::Resources) => {
                if let Some(tree) = self.resources_tree() {
                    f.gauges = Some(self.resources_gauges(b, &tree, ui, cx));
                    f.list = self.resources_list(b, tree, ui, cx);
                }
                f.foot = browsers.then(|| FOOT.into_any_element());
            }
        }
        let panel = frame(f, ui, window_h).on_mouse_down_out(cx.listener(
            |this, event: &MouseDownEvent, _, cx| {
                // A press on the gauge is its own (it closes it), not "outside".
                if !popup::outside(event.position, &[this.resources.gauge_at.get()]) {
                    return;
                }
                this.resources.set_open(false);
                cx.notify();
            },
        ));
        above_bar(panel, gpui::Anchor::BottomLeft)
    }

    /// The rows as last read; none before the first read.
    pub(crate) fn resources_tree(&self) -> Option<Tree> {
        let r = &self.resources;
        let read = Read {
            b: r.shown()?,
            programs: &r.programs,
            model: &self.model,
            sort: r.sort,
            standing: &|tab| self.standing(tab),
        };
        Some(tree(&read, &r.ranks))
    }

    fn standing(&self, tab: TabId) -> Standing {
        let Some(slot) = self.agents.slot(tab) else {
            return Standing::Plain;
        };
        let finished = slot.shown_status() == Status::Done && slot.shown_running() == 0;
        match () {
            () if slot.asleep => Standing::Asleep,
            () if self.resources.sleepy.contains(&tab) => Standing::Sleepy,
            () if finished => Standing::Finished,
            () => Standing::Plain,
        }
    }

    fn resources_list(
        &self,
        b: &Breakdown<TabId>,
        tree: Tree,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let look = Look {
            ui,
            sort: self.resources.sort,
            cores: b.cores(),
            memory: memory_gauge(b),
        };
        let quiet_cost = tree.quiet_cost();
        let mut list: Vec<Block> = Vec::new();
        for space in &tree.spaces {
            list.push(self.space_block(space, &look, cx));
        }
        if !tree.quiet.is_empty() {
            let key = Fold::QuietWorkspaces;
            let open = self.resources.folds.is_open(key);
            list.extend(fold(key, &self.resources.folds, || {
                let spaces = tree.quiet.iter();
                spaces.map(|s| self.space_block(s, &look, cx)).collect()
            }));
            let (words, end) = match open {
                true => ("Fold quiet workspaces".into(), None),
                false => (
                    format!("{} quiet workspaces", tree.quiet.len()),
                    Some(look.cost("quiet-cost", &quiet_cost, false)),
                ),
            };
            list.push(quiet_line(words, key, end, ui, toggle(key, cx)));
        }
        list.push(self.own_block(&tree, &look, cx));
        list.into_iter().map(|b| b.element).collect()
    }

    /// A workspace: its title and, unless it is folded, its tabs.
    fn space_block(&self, space: &Space, look: &Look, cx: &Context<Self>) -> Block {
        let (id, ui) = (space.id, look.ui);
        let folds = &self.resources.folds;
        let whose = Whose::Space(id);
        let color = self.owner_color(whose, &ui);
        let key = Fold::Workspace(id);
        let open = folds.is_open(key);
        let alone = space.tabs.len() + space.quiet.len() == 1;
        // Open, its tabs have the numbers: the title keeps a quiet total, none for a single tab.
        let mut end = Vec::new();
        if !open {
            end.extend(look.cells(&space.cost, color, TAB_PIP));
        }
        if !open || !alone {
            end.push(look.cost(format!("cost-{}", id.0), &space.cost, !open));
        }
        let head = Title {
            id: SharedString::from(format!("title-{}", id.0)).into(),
            color,
            name: self.owner_name(whose),
            open,
            turned: folds.turned(key),
            end,
        };
        let head = title(head, ui, toggle(key, cx));
        let inside = fold(key, folds, || {
            let tabs = space.tabs.iter();
            let mut rows: Vec<Block> = tabs.map(|t| self.tab_block(t, color, look, cx)).collect();
            if !space.quiet.is_empty() {
                let key = Fold::QuietTabs(id);
                rows.extend(fold(key, folds, || {
                    let tabs = space.quiet.iter();
                    tabs.map(|t| self.tab_block(t, color, look, cx)).collect()
                }));
                let words = match (folds.is_open(key), space.quiet.len()) {
                    (true, _) => "Fold quiet tabs".into(),
                    (false, 1) => "1 quiet tab".into(),
                    (false, n) => format!("{n} quiet tabs"),
                };
                rows.push(quiet_line(words, key, None, ui, toggle(key, cx)));
            }
            rows
        });
        self.pointable(whose, [Some(head), inside], cx)
    }

    fn tab_block(
        &self,
        tab: &TabLine,
        color: alacritty_terminal::vte::ansi::Rgb,
        look: &Look,
        cx: &Context<Self>,
    ) -> Block {
        let (id, ui) = (tab.id, look.ui);
        let key = Fold::Tab(id);
        let row = TabRow {
            id: format!("tab-{}", id.0).into(),
            tile: self.bar_tile(Some(id), ui, cx),
            name: self.bar_tab_name(id),
            second: tab.second.clone().into(),
            meter: look.cells(&tab.cost, color, TAB_PIP),
            button: tab.sleepy.then(|| sleep_button(id, ui, cx)),
            figures: look.cost(format!("tab-cost-{}", id.0), &tab.cost, true),
            go: Some(go_to(id, cx)),
        };
        let folds = &self.resources.folds;
        let inside = fold(key, folds, || {
            program_rows(&format!("{}", id.0), &tab.programs, color, look)
        });
        tab_block(row, folds.is_open(key), inside, ui, toggle(key, cx))
    }

    /// fuxx itself, last.
    fn own_block(&self, tree: &Tree, look: &Look, cx: &Context<Self>) -> Block {
        let ui = look.ui;
        let color = ui.spaces.fuxx;
        let key = Fold::Fuxx;
        let row = TabRow {
            id: "tab-fuxx".into(),
            tile: self.bar_tile(None, ui, cx),
            name: "fuxx".into(),
            second: "The app and its background service".into(),
            meter: look.cells(&tree.fuxx.cost, color, TAB_PIP),
            button: None,
            figures: look.cost("tab-cost-fuxx", &tree.fuxx.cost, true),
            go: None,
        };
        let folds = &self.resources.folds;
        let programs = &tree.fuxx.programs;
        let inside = fold(key, folds, || program_rows("fuxx", programs, color, look));
        let row = tab_block(row, folds.is_open(key), inside, ui, toggle(key, cx));
        let above = Block {
            height: 10.0,
            element: div().flex_none().h(px(10.0)).into_any_element(),
        };
        self.pointable(Whose::Fuxx, [Some(above), Some(row)], cx)
    }

    /// Sleep was clicked on agent tab `tab`'s row: it falls asleep if M11ba's rule still lets it
    /// on the processes read afresh (`AgentTab::sleep_now`).
    fn sleep_resources_tab(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if let Some(slot) = self.agents.slot(tab) {
            slot.view.update(cx, |t, cx| t.sleep_now(cx));
        }
        self.resources.sleepy.remove(&tab);
        cx.notify();
    }
}

/// An opened tab's programs, `of` whom.
fn program_rows(
    of: &str,
    programs: &[Program],
    color: alacritty_terminal::vte::ansi::Rgb,
    look: &Look,
) -> Vec<Block> {
    let row = |(i, p): (usize, &Program)| {
        let r = SmallRow {
            id: SharedString::from(format!("program-{of}-{i}")).into(),
            name: p.name.clone().into(),
            beside: (p.count > 1).then(|| format!("\u{d7}{}", p.count).into()),
            meter: look.cells(&p.cost, color, PROGRAM_PIP),
            figures: look.cost(format!("program-cost-{of}-{i}"), &p.cost, true),
            still: false,
            tip: processes(p).into(),
        };
        small_row(r, look.ui)
    };
    let rows = programs.iter().enumerate().map(row);
    padded(rows.collect())
}

/// `program`'s processes with their ids, a line each.
fn processes(program: &Program) -> String {
    let named = program.processes.iter().take(NAMED);
    let mut lines: Vec<String> = named
        .map(|(pid, name)| format!("{name} \u{b7} {pid}"))
        .collect();
    if let Some(more @ 1..) = program.processes.len().checked_sub(NAMED) {
        lines.push(format!("and {more} more"));
    }
    if program.ended {
        lines.push("With programs it ran that have ended".into());
    }
    lines.join("\n")
}

fn sleep_button(tab: TabId, ui: UiColors, cx: &Context<Workspace>) -> AnyElement {
    div()
        .id(("resources-sleep", tab.0 as usize))
        .flex_none()
        .px(px(8.0))
        .rounded(px(7.0))
        .border_1()
        .border_color(hsla(ui.panel_border))
        .bg(hsla(ui.panel))
        .text_size(px(text::META))
        .line_height(px(20.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hsla(lift(&ui, 0.10))))
        .child("Sleep")
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.sleep_resources_tab(tab, cx);
        }))
        .into_any_element()
}

/// A click that folds or opens `key` (both views share what is folded).
pub(super) fn toggle(
    key: Fold,
    cx: &Context<Workspace>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this: &mut Workspace, _: &ClickEvent, _, cx| {
        this.resources.folds.toggle(key);
        cx.notify();
    })
}
