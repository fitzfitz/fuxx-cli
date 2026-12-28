//! The Files tree's rows as drawn: icon, name, git mark, indent guides, and the inline Rename and New boxes in place.

use std::path::Path;
use std::rc::Rc;

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_ui::components::popup::{self, Placement};
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FontWeight, MouseButton, MouseDownEvent, div,
    prelude::*, px,
};

use super::{FILE_ICON, FILE_NAME, FILE_ROW};
use crate::file_tree::Row;
use crate::workspace::Workspace;
use fuxx_git::status::Mark;
use fuxx_ui::components::name_input::NameInput;
use fuxx_ui::components::panel_kit::{
    ICON, PILL_INSET, PILL_PAD, PILL_RADIUS, SMALL, file_icon, mark_ink,
};
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::{Theme, UiColors};

/// How far each level of the tree is indented (part 4: 16, was 14).
pub(super) const INDENT: f32 = 16.0;
/// Between a row's icon and its name.
const ICON_GAP: f32 = 7.0;
/// The room left of a row's mark letter.
const MARK_GAP: f32 = 6.0;

/// Where a row `depth` levels down draws its indent guides (part 4): the x (from its pill's
/// left) of each level above it, down the middle of that level's icon.
pub fn guides(depth: usize) -> Vec<f32> {
    (0..depth)
        .map(|d| PILL_PAD + d as f32 * INDENT + FILE_ICON / 2.0)
        .collect()
}

/// The colours the tree's rows are drawn in, worked out once per frame (not per row): the
/// chrome's, and each git mark's (`mark_color`).
pub(super) struct RowInks {
    ui: UiColors,
    marks: [Rgb; 3],
}

impl RowInks {
    /// Worked out from one `theme.ui()` (not one per mark).
    pub(super) fn of(theme: &Theme) -> Self {
        let ui = theme.ui();
        Self {
            marks: [Mark::Modified, Mark::Added, Mark::Deleted].map(|m| mark_ink(m, theme, &ui)),
            ui,
        }
    }

    pub(super) fn mark(&self, mark: Mark) -> Rgb {
        let at = match mark {
            Mark::Modified => 0,
            Mark::Added => 1,
            Mark::Deleted => 2,
        };
        self.marks[at]
    }
}

/// How a tree row shows its git mark (part 4, Files A): what sits at its right (a file's
/// letter, a folder's dot), whether its name takes the mark's colour (a file's only) and
/// whether the name is struck through (a deleted file).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MarkLook {
    pub tail: Option<&'static str>,
    pub name_marked: bool,
    pub struck: bool,
}

/// `MarkLook` for an entry (`is_dir`) with `mark`.
pub(crate) fn mark_look(is_dir: bool, mark: Option<Mark>) -> MarkLook {
    match (is_dir, mark) {
        (_, None) => MarkLook::default(),
        (true, Some(_)) => MarkLook {
            tail: Some("\u{2022}"),
            name_marked: false,
            struck: false,
        },
        (false, Some(m)) => MarkLook {
            tail: Some(mark_letter(m)),
            name_marked: true,
            struck: m == Mark::Deleted,
        },
    }
}

fn mark_letter(mark: Mark) -> &'static str {
    match mark {
        Mark::Modified => "M",
        Mark::Added => "A",
        Mark::Deleted => "D",
    }
}

/// Tree row `i` (part 4, Files A, no triangles): a pill inset from the card's sides, indented
/// 16 pt a level (a hairline guide for each level above it), the icon (a folder, open while
/// expanded, or a file's page; all in one quiet grey), its name and, at the right, its mark
/// (`mark_look`: a file's letter, its name in the mark's colour, struck through when deleted;
/// a folder's dot); filled while `selected`, else on hover. A click on it is `files_click` (a
/// folder opens or closes). A `… N more` row is only its text (and its guides).
/// An inline box drawn in a Files row (batch 3, chore 7): the box, and what is wrong with its
/// name (shown floating under the row).
type RowBox<'a> = (&'a Entity<NameInput>, Option<&'a str>);

/// What is wrong with a box's name, floating just under its row (the rows below keep their
/// places), in the danger colour.
fn box_problem(problem: Option<&str>, ui: &UiColors) -> Option<AnyElement> {
    let problem = problem?.to_string();
    let ink = ui.menu_danger;
    let tip = fuxx_ui::components::tip::tip_box(problem.into(), ui).text_color(hsla(ink));
    Some(
        div()
            .absolute()
            .left(px(0.0))
            .bottom(px(0.0))
            .size(px(0.0))
            .child(popup::placed(
                Placement::here().snap_to_window().over(),
                tip,
            ))
            .into_any_element(),
    )
}

fn new_entry_row(depth: usize, is_dir: bool, edit: RowBox, ui: &UiColors, cx: &App) -> AnyElement {
    let left = PILL_PAD + depth as f32 * INDENT;
    div()
        .h(px(FILE_ROW))
        .w_full()
        .px(px(PILL_INSET))
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .h_full()
                .w_full()
                .pl(px(left))
                .pr(px(PILL_PAD))
                .text_size(px(FILE_NAME))
                .child(
                    div()
                        .flex_none()
                        .size(px(FILE_ICON))
                        .mr(px(ICON_GAP))
                        .child(file_icon("", is_dir, false, FILE_ICON, ui, cx)),
                )
                .child(div().flex_1().min_w(px(0.0)).child(edit.0.clone()))
                .children(box_problem(edit.1, ui)),
        )
        .into_any_element()
}

fn file_row(
    i: usize,
    row: &Row,
    selected: Option<&Path>,
    rename: Option<RowBox>,
    root: Option<&Path>,
    inks: &RowInks,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let ui = inks.ui;
    let left = PILL_PAD + row.depth as f32 * INDENT;
    // 1 pt lines the row's full height, so they join from row to row.
    let lines = guides(row.depth).into_iter().map(|x| {
        div()
            .absolute()
            .top_0()
            .left(px(x - 0.5))
            .w(px(1.0))
            .h_full()
            .bg(hsla(ui.guide))
    });
    let pill = div()
        .id(("file-row", i))
        .relative()
        .flex()
        .items_center()
        .h_full()
        .w_full()
        .pl(px(left))
        .pr(px(PILL_PAD))
        .rounded(px(PILL_RADIUS))
        .text_size(px(FILE_NAME))
        .children(lines);
    // The pill in its row: inset from the card's sides.
    let place = |pill: AnyElement| {
        div()
            .h(px(FILE_ROW))
            .w_full()
            .px(px(PILL_INSET))
            .child(pill)
            .into_any_element()
    };
    if let Some(more) = row.more {
        return place(
            pill
                // Under the names: past the icon and its gap.
                .pl(px(left + ICON + ICON_GAP))
                .text_color(hsla(ui.text_faint))
                .child(format!("\u{2026} {more} more"))
                .into_any_element(),
        );
    }
    let chosen = selected == Some(row.rel.as_path());
    let name = row
        .rel
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let look = mark_look(row.is_dir, row.mark);
    let mark_ink = row.mark.map(|m| inks.mark(m));
    let name_ink = match mark_ink {
        Some(ink) if look.name_marked => ink,
        _ => ui.text,
    };
    // Its kind's logo (the icons chore, 2026-12-04); a changed file's colour stays on its name.
    let kind = file_icon(&name, row.is_dir, row.expanded, FILE_ICON, &ui, cx);
    let (rel, is_dir) = (row.rel.clone(), row.is_dir);
    let hover = ui.side_hover;
    let (menu_rel, ctrl_rel) = (rel.clone(), rel.clone());
    // Batch 3, chore 5: dragged to an agent tab, it becomes a path pill (to a terminal, its
    // path typed). Not while it is being renamed.
    let drag = root
        .filter(|_| rename.is_none())
        .map(|root| fuxx_workspace::drag::PathDrag {
            paths: vec![fuxx_workspace::drag::DraggedPath {
                path: root.join(&rel),
                is_dir,
            }],
        });
    // Batch 3, chore 7: renaming this row: its box in place of the name.
    let name: AnyElement = match rename {
        Some((input, problem)) => div()
            .relative()
            .flex_1()
            .min_w(px(0.0))
            .child(input.clone())
            .children(box_problem(problem, &ui))
            .into_any_element(),
        None => div()
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_color(hsla(name_ink))
            .when(look.struck, |n| n.line_through())
            .child(name)
            .into_any_element(),
    };
    place(
        pill.when(chosen, |r| r.bg(hsla(ui.side_selected)))
            .when(!chosen, |r| r.hover(move |s| s.bg(hsla(hover))))
            .cursor_pointer()
            .child(
                div()
                    .flex_none()
                    .size(px(FILE_ICON))
                    .mr(px(ICON_GAP))
                    .child(kind),
            )
            .child(name)
            .children(look.tail.zip(mark_ink).map(|(tail, ink)| {
                div()
                    .flex_none()
                    .ml(px(MARK_GAP))
                    .text_size(px(SMALL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(hsla(ink))
                    .child(tail)
            }))
            .when_some(drag, |row, drag| {
                row.on_drag(drag, |dragged, _, window, cx| {
                    crate::agent_tab::pills::hold_drag_copy(window, cx);
                    cx.new(|_| crate::agent_tab::pills::PathsChip::of(dragged))
                })
            })
            // Batch 3, chore 7: its menu (the row selected), on a right-click or a ⌃-click.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.files_row_menu(menu_rel.clone(), is_dir, e.position, window, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    if e.modifiers.control {
                        cx.stop_propagation();
                        this.files_row_menu(ctrl_rel.clone(), is_dir, e.position, window, cx)
                    }
                }),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.modifiers().control {
                    return; // its press opened the menu
                }
                // A folder's double-click: the terminal goes there (its first click opened it). A
                // file's single click previews it, its double click opens it for good (M11t).
                let double = event.click_count() == 2;
                if is_dir && double {
                    this.files_cd(&rel, cx);
                } else {
                    this.files_click(&rel, is_dir, !double, window, cx)
                }
            }))
            .into_any_element(),
    )
}

impl Workspace {
    /// This frame's rows, and the selected one scrolled into view where asked (once it shows).
    pub(super) fn update_file_rows(&mut self) {
        let files = &mut self.panels.files;
        let Some(tree) = files.tree.as_ref() else {
            files.rows = Rc::default();
            return;
        };
        // Built again only when the tree or the filter changed: not for a terminal's redraw.
        files.rows = files.cache.rows(tree, &files.query);
        let Some(strategy) = files.reveal else {
            return;
        };
        let at = tree.selected().and_then(|s| {
            files
                .rows
                .iter()
                .position(|r| r.more.is_none() && r.rel == s)
        });
        if let Some(at) = at {
            files.scroll.scroll_to_item(at, strategy);
            files.reveal = None;
        } else if !files.rows.is_empty() && tree.wanted().is_empty() {
            files.reveal = None; // it won't show
        }
    }

    /// The Files list's rows `range` (batch 3, chore 7: with the New box's row under its
    /// folder, and the Rename box in its row).
    pub(super) fn file_rows(
        &self,
        range: std::ops::Range<usize>,
        inks: &RowInks,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        use crate::files_menu::EditKind;
        let files = &self.panels.files;
        let selected = files.tree.as_ref().and_then(|t| t.selected());
        let root = files.tree.as_ref().map(|t| t.root().to_path_buf());
        let edit = files.edit.as_ref();
        let new_at = edit.and_then(|e| match &e.kind {
            EditKind::New { parent, is_dir } => {
                let at = crate::files_menu::new_row_at(&files.rows, parent);
                let depth = match at.checked_sub(1).and_then(|i| files.rows.get(i)) {
                    Some(r) if !parent.as_os_str().is_empty() => r.depth + 1,
                    _ => 0,
                };
                Some((at, depth, *is_dir, e))
            }
            EditKind::Rename { .. } => None,
        });
        let renaming = edit.and_then(|e| match &e.kind {
            EditKind::Rename { rel, .. } => Some((rel.as_path(), (&e.input, e.problem.as_deref()))),
            EditKind::New { .. } => None,
        });
        let mut out = Vec::new();
        for i in range {
            let row_i = match new_at {
                Some((at, depth, is_dir, e)) if i == at => {
                    out.push(new_entry_row(
                        depth,
                        is_dir,
                        (&e.input, e.problem.as_deref()),
                        &inks.ui,
                        cx,
                    ));
                    continue;
                }
                Some((at, ..)) if i > at => i - 1,
                _ => i,
            };
            let Some(row) = files.rows.get(row_i) else {
                continue;
            };
            let rename = renaming
                .filter(|(rel, _)| row.more.is_none() && row.rel == *rel)
                .map(|(_, b)| b);
            out.push(file_row(
                row_i,
                row,
                selected,
                rename,
                root.as_deref(),
                inks,
                cx,
            ));
        }
        out
    }
}
