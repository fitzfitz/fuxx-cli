//! The list both views of the resources popover draw (M11bo): a workspace's title and its tabs, a line for its quiet tabs
//! and one for the quiet workspaces, fuxx itself last. Must not: know what the figures and the meters are of; each view
//! hands in how it draws them (`Look`).

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_ui::theme::UiColors;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

use super::groups::{Group, Groups, Line};
use super::popover::{Block, Fold, Spot, TabRow, Title, Whose, fold, quiet_line, tab_block, title};
use super::resources_popover::toggle;
use crate::workspace::Workspace;

/// Room over fuxx's own row.
const ABOVE_OWN: f32 = 10.0;

/// How a view draws what its rows amount to.
pub(super) trait Look<L: Line> {
    /// The two figures of `sum`, `strong` where they are the row's own point.
    fn figures(&self, id: SharedString, sum: &L::Sum, strong: bool) -> AnyElement;
    /// A folded workspace's meter; none: nothing to show.
    fn meter(&self, group: &Group<L>, color: Rgb) -> Option<AnyElement>;
    /// A tab's row with what it lists.
    fn tab(&self, line: &L, color: Rgb) -> Block;
}

impl Workspace {
    /// Every workspace of `groups`, the quiet ones behind their line.
    pub(super) fn group_blocks<L: Line>(
        &self,
        groups: &Groups<L>,
        look: &impl Look<L>,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Vec<Block> {
        let blocks = |all: &[Group<L>]| -> Vec<Block> {
            all.iter()
                .map(|g| self.group_block(g, look, ui, cx))
                .collect()
        };
        let mut list = blocks(&groups.spaces);
        if !groups.quiet.is_empty() {
            let key = Fold::QuietWorkspaces;
            let folds = &self.resources.folds;
            list.extend(fold(key, folds, || blocks(&groups.quiet)));
            let (words, end) = match folds.is_open(key) {
                true => ("Fold quiet workspaces".into(), None),
                false => (
                    format!("{} quiet workspaces", groups.quiet.len()),
                    Some(look.figures("quiet-sum".into(), &groups.quiet_sum(), false)),
                ),
            };
            let hot = self.hot(Spot::Fold(key));
            list.push(quiet_line(words, key, end, hot, ui, toggle(key, cx)));
        }
        list
    }

    /// A workspace: its title and, unless it is folded, its tabs.
    fn group_block<L: Line>(
        &self,
        group: &Group<L>,
        look: &impl Look<L>,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Block {
        let id = group.id;
        let folds = &self.resources.folds;
        let whose = Whose::Space(id);
        let color = self.owner_color(whose, &ui);
        let key = Fold::Workspace(id);
        let open = folds.is_open(key);
        let alone = group.tabs.len() + group.quiet.len() == 1;
        // Open, its tabs have the numbers: the title keeps a quiet total, none for a single tab.
        let mut end = Vec::new();
        if !open {
            end.extend(look.meter(group, color));
        }
        if !open || !alone {
            end.push(look.figures(format!("sum-{}", id.0).into(), &group.sum, !open));
        }
        let head = Title {
            id: SharedString::from(format!("title-{}", id.0)).into(),
            color,
            name: self.owner_name(whose),
            open,
            turned: folds.turned(key),
            end,
            hot: self.hot(Spot::Fold(key)),
        };
        let head = title(head, ui, toggle(key, cx));
        let inside = fold(key, folds, || {
            let tabs =
                |all: &[L]| -> Vec<Block> { all.iter().map(|t| look.tab(t, color)).collect() };
            let mut rows = tabs(&group.tabs);
            if !group.quiet.is_empty() {
                let key = Fold::QuietTabs(id);
                rows.extend(fold(key, folds, || tabs(&group.quiet)));
                let words = match (folds.is_open(key), group.quiet.len()) {
                    (true, _) => "Fold quiet tabs".into(),
                    (false, 1) => "1 quiet tab".into(),
                    (false, n) => format!("{n} quiet tabs"),
                };
                let hot = self.hot(Spot::Fold(key));
                rows.push(quiet_line(words, key, None, hot, ui, toggle(key, cx)));
            }
            rows
        });
        self.pointable(whose, [Some(head), inside], cx)
    }

    /// fuxx itself, last: `row` with what it lists.
    pub(super) fn own_block(
        &self,
        row: TabRow,
        inside: impl FnOnce() -> Vec<Block>,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Block {
        let (key, folds) = (Fold::Fuxx, &self.resources.folds);
        let inside = fold(key, folds, inside);
        let row = tab_block(row, folds.is_open(key), inside, ui, toggle(key, cx));
        let above = Block::new(ABOVE_OWN, div().flex_none().h(px(ABOVE_OWN)));
        self.pointable(Whose::Fuxx, [Some(above), Some(row)], cx)
    }
}
