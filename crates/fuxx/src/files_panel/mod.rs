//! The right sidebar's Files panel (M11g; a module of its own since Arch 3c): the tree of the followed folder's
//! repo (`file_tree::FileTree`), rooted at the repo's top folder with the terminal's folder
//! open and selected, else at the folder itself. Folders are listed one at a time as they open,
//! each with one `git check-ignore` batch; marks come from `git status`. All of it runs on the
//! background executor, again when the sidebar is shown, when the terminal or its folder
//! changes, and every 2 s while it can be seen (`back_off`: longer, up to 30 s, while git status
//! fails or hits its cap; a failed git answer keeps the marks and ignored files shown). Above it
//! (M11v part 4, "Files A") the root header: the root's name (its whole path in the tooltip; a
//! click folds the whole tree away, remembered per root for the run, its thin chevron turning
//! › ), and collapse all as an icon button; then a borderless filter field; ↑ ↓ → ← Return and
//! Esc in it (key context `FileTree`); a click on a file opens it in a file tab. Rows have no
//! triangles: a folder's open or closed icon says it, all icons one quiet grey, only changed
//! files in colour (`mark_look`), hairline indent guides (`guides`). The panel has its own
//! focus: closing the sidebar while it has the keyboard gives the keyboard to the focused tab.
//! An SSH terminal's files aren't shown. M11ac: the tree follows the focused pane's file tab (its row
//! selected, its folders opened, scrolled into view; a file outside the root changes nothing; a
//! terminal focused keeps the selection). The sizes all the panels share are `panel_kit`'s.

mod keys;
mod refresh;
mod rows;
mod state;

use fuxx_ui::theme::ActiveTheme;

use gpui::{
    AnyElement, AnyView, ClickEvent, Context, Focusable, FontWeight, MouseButton, MouseDownEvent,
    SharedString, Window, actions, div, prelude::*, px, uniform_list,
};

use crate::file_tree::FileTree;
use crate::panel_kit::{
    EDGE, HEADER, HEADER_BUTTON, NAME, NO_FOLDER, TITLE_PAD, header_button, note, repo_card,
    thin_chevron,
};
use crate::sidebar_toggle::Tip;
use crate::tab_bar::{self, Glyph};
use crate::workspace::Workspace;
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_ui::icons::Icon;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_workspace::panel::PanelKind;
use rows::RowInks;
pub(crate) use state::FilesPanel;

// Bound in main.rs with the "FileTree" key context (the panel, its filter box included).
actions!(
    file_tree,
    [
        SelectPrev,
        SelectNext,
        ExpandSelected,
        CollapseSelected,
        OpenSelected,
        BackToPane,
        /// Batch 3, chore 7: the selected row's path (⌥⌘C), from the root (⌥⇧⌘C), to the Trash
        /// (⌘⌫), and the last one trashed put back (⌘Z).
        CopyPath,
        CopyRelativePath,
        TrashSelected,
        PutBack
    ]
);

/// The Files tree's rows, names and icons, slightly bigger than the others' (the fold motion chore, 2026-12-08).
pub(crate) const FILE_ROW: f32 = 26.0;
pub(crate) const FILE_NAME: f32 = 13.0;
pub(crate) const FILE_ICON: f32 = 14.0;
/// The filter field under the Files header: its height, its corners, its room from the panel's
/// sides, its padding and the room under it; its search icon (a quiet field since the
/// designer's redesign: 30, corners 8, 8 from the sides).
pub(crate) const FILTER: f32 = 30.0;
pub(super) const FILTER_RADIUS: f32 = 8.0;
pub(crate) const FILTER_SIDE: f32 = 8.0;
const FILTER_PAD: f32 = 10.0;
pub(crate) const FILTER_BELOW: f32 = 8.0;
const FILTER_ICON: f32 = 14.0;
const FILTER_TEXT: f32 = 13.0;
/// The band holding the filter field, under the header.
pub(crate) const FILTER_BAND: f32 = FILTER + FILTER_BELOW;
/// The tree's room above its first row and below its last.
pub(crate) const LIST_TOP: f32 = 2.0;
const COLLAPSE_ALL_TIP: &str = "Collapse all folders";
const FILTER_PLACEHOLDER: &str = "Filter files";
const SSH_NOTE: &str = "Files aren't shown for SSH terminals.";
const NO_MATCH: &str = "No file matches.";

/// How the sessions file names it (`right_sidebar_panel`).
pub(crate) const KEY: &str = "files";

/// The panel, as the right sidebar lists it.
pub(crate) fn panel() -> PanelKind<Workspace> {
    PanelKind::<Workspace>::new(KEY, "Files", Icon::Folder, |w, room, _, cx| {
        w.render_files_panel(room.ui, room.width, cx)
    })
    .goes_stale(|w| w.panels.files.go_stale())
    .refreshes(Workspace::refresh_files)
    .prepares(Workspace::prepare_files_panel)
    .holds_keys(|w, window, cx| {
        let focus = w.panels.files.focus.as_ref();
        focus.is_some_and(|f| f.contains_focused(window, cx))
    })
}

impl Workspace {
    /// Before a frame that draws the sidebar: the filter box and focus made, the follow checked,
    /// the rows brought in step.
    fn prepare_files_panel(&mut self, drawn: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !drawn {
            return;
        }
        self.ensure_files_panel(window, cx);
        // The follow runs where the focused tab changes (`note_active`) and where a tree
        // arrives; nothing visible changes in a frame. A route that missed it is caught here,
        // after the frame (a read now, the follow deferred).
        let path = self.focused_file_tab().map(|v| v.read(cx).path.clone());
        if self.panels.files.wants_follow(path.as_deref()) {
            #[cfg(feature = "ui-shots")]
            self.panels
                .files
                .late_follows
                .set(self.panels.files.late_follows.get() + 1);
            let this = cx.entity().downgrade();
            cx.defer(move |cx| {
                this.update(cx, |this, cx| this.follow_active_file(cx)).ok();
            });
        }
        self.update_file_rows();
    }

    /// The Files panel's focus and filter box, made once (they need a window).
    fn ensure_files_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.panels.files.focus.is_none() {
            self.panels.files.focus = Some(cx.focus_handle());
        }
        if self.panels.files.input.is_some() {
            return;
        }
        // Bare: the filter field draws its fill (part 4).
        let input = cx.new(|cx| {
            let mut input = NameInput::new(String::new(), window, cx);
            input.bare();
            input
        });
        let events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            match event {
                NameInputEvent::Confirm(_) => this.files_open_selected(window, cx),
                // Esc while typing (not the box losing focus): back to the pane.
                NameInputEvent::Cancel => {
                    if input.read(cx).focus_handle(cx).is_focused(window) {
                        this.focus_active(window, cx);
                    }
                }
            }
        });
        let changes = cx.observe(&input, |this, input, cx| {
            let text = input.read(cx).text().to_string();
            this.files_query_changed(text, cx);
        });
        let files = &mut self.panels.files;
        files.input = Some(input);
        files._subscriptions = vec![events, changes];
    }

    /// The Files panel follows the focused pane's file tab (M11ac, `FilesPanel::follow`):
    /// called where the focused tab changes (`note_active`: a click, a key, a file opened, a
    /// tab closed) and where a new tree arrives, never inside a frame; the folders a reveal
    /// opened are listed off the UI thread.
    pub(crate) fn follow_active_file(&mut self, cx: &mut Context<Self>) {
        let path = self.focused_file_tab().map(|v| v.read(cx).path.clone());
        if let Some(list) = self.panels.files.follow(path.as_deref()) {
            self.files_list(list, cx);
            cx.notify();
        }
    }

    /// The root header (part 4, Files A, 42 pt): the root folder's name (14 pt semibold on the
    /// 12 pt edge; its whole path in its tooltip), a thin chevron after it (⌄, › while folded
    /// away) and, at the right, collapse all as an icon button. A click on the name folds the
    /// root away or brings it back.
    fn render_root_header(
        &self,
        tree: &FileTree,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let root = tree.root();
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string());
        let full: SharedString = root.display().to_string().into();
        let collapse_all = header_button(
            "files-collapse-all",
            Glyph::CollapseAll,
            COLLAPSE_ALL_TIP,
            ui,
        )
        // Its press and click are its own, not the name's.
        .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
            cx.stop_propagation()
        })
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.files_collapse_all(cx)
        }));
        // The folder's name and its chevron: one quiet button (the designer's redesign).
        let title = div()
            .id("files-root")
            .flex()
            .flex_shrink(1.0)
            .min_w(px(0.0))
            .items_center()
            .gap(px(4.0))
            .h(px(HEADER_BUTTON))
            .px(px(TITLE_PAD))
            .rounded(px(6.0))
            .hover(move |s| s.bg(hsla(ui.side_tab_hover)))
            .cursor_pointer()
            .tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(full.clone())).into() })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.files_toggle_root(cx)))
            .child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .text_size(px(NAME))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(hsla(ui.text))
                    .child(name),
            )
            .child(thin_chevron(!tree.root_collapsed(), ui.text_dim));
        let (outer, card) = repo_card(HEADER);
        outer
            .child(
                card.pl(px(EDGE - TITLE_PAD))
                    .child(title)
                    .child(div().flex_1())
                    .child(collapse_all),
            )
            .into_any_element()
    }

    /// The Files panel under the strip: the root header, the filter box, then the tree
    /// (or what stands in for it: an SSH terminal's note, no folder, no match); with the root
    /// folded away, the header alone. It has its own focus, and the tree's keys (key context
    /// `FileTree`, the box included: ↑ ↓ move through the rows while typing).
    /// (`_width`: nothing here is cut to a measured width since part 4 took the path line away.)
    fn render_files_panel(&self, ui: UiColors, _width: f32, cx: &mut Context<Self>) -> AnyElement {
        let files = &self.panels.files;
        let note = |text: &'static str| note(&ui, text);
        let ssh = self.followed_ssh();
        let tree = files.tree.as_ref().filter(|_| !ssh);
        let folded = tree.is_some_and(FileTree::root_collapsed);
        let header = tree.map(|tree| self.render_root_header(tree, ui, cx));
        let body = if ssh {
            Some(note(SSH_NOTE))
        } else if folded {
            None
        } else if files.tree.is_none() {
            // Nothing to look at; else its tree is on its way.
            self.right_sidebar_folder(cx)
                .is_none()
                .then(|| note(NO_FOLDER))
        } else if files.rows.is_empty() && !files.query.trim().is_empty() {
            Some(note(NO_MATCH))
        } else {
            // Batch 3, chore 7: the New box is a row of its own under its folder.
            let extra = usize::from(matches!(
                files.edit.as_ref().map(|e| &e.kind),
                Some(crate::files_menu::EditKind::New { .. })
            ));
            let list = uniform_list(
                "file-rows",
                files.rows.len() + extra,
                cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                    let inks = RowInks::of(cx.theme());
                    this.file_rows(range, &inks, cx)
                }),
            )
            .track_scroll(&files.scroll)
            .pt(px(LIST_TOP))
            .size_full();
            Some(list.into_any_element())
        };
        let filter = files
            .input
            .clone()
            .filter(|_| !ssh && files.tree.is_some() && !folded)
            .map(|input| {
                let empty = input.read(cx).text().is_empty();
                let focus_box = input.clone();
                // Part 4: a borderless field filled one step darker than the panel (`raised`,
                // M11al §6.5), a search icon, then the box (bare: the field is its edge).
                let field = div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(FILTER))
                    .w_full()
                    .px(px(FILTER_PAD))
                    .rounded(px(FILTER_RADIUS))
                    .bg(hsla(ui.side_field))
                    .child(tab_bar::footer_glyph(
                        Glyph::Search,
                        ui.text_dim,
                        FILTER_ICON,
                    ))
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(FILTER_TEXT))
                            .text_color(hsla(ui.text))
                            .child(input)
                            .when(empty, |field| {
                                field.child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        // Clear of the caret at the start (its
                                        // width and 1 pt).
                                        .left(px(fuxx_ui::components::cursor_look::PLACEHOLDER_IN))
                                        .text_color(hsla(ui.text_dim))
                                        .child(FILTER_PLACEHOLDER),
                                )
                            }),
                    );
                div()
                    .flex_none()
                    .h(px(FILTER_BAND))
                    .px(px(FILTER_SIDE))
                    .pb(px(FILTER_BELOW))
                    // The box keeps its clicks from reaching whatever holds it, so it takes the
                    // keyboard here, before they arrive.
                    .capture_any_mouse_down(move |_, window, cx| {
                        let focus = focus_box.read(cx).focus_handle(cx);
                        focus.focus(window, cx);
                    })
                    .child(field)
            });
        let panel = div()
            .id("files-panel")
            .key_context("FileTree")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .on_action(cx.listener(|this, _: &SelectPrev, window, cx| {
                this.files_key(
                    |tree, query| {
                        tree.select_prev(query);
                        None
                    },
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &SelectNext, window, cx| {
                this.files_key(
                    |tree, query| {
                        tree.select_next(query);
                        None
                    },
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &ExpandSelected, window, cx| {
                this.files_key(|tree, query| tree.expand_selected(query), window, cx)
            }))
            .on_action(cx.listener(|this, _: &CollapseSelected, window, cx| {
                this.files_key(
                    |tree, query| {
                        tree.collapse_selected(query);
                        None
                    },
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &OpenSelected, window, cx| {
                this.files_open_selected(window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &BackToPane, window, cx| this.focus_active(window, cx)),
            )
            // Batch 3, chore 7: the menu's keys, on the selected row.
            .on_action(cx.listener(|this, _: &CopyPath, window, cx| {
                this.files_key_action(crate::context_menu::MenuAction::CopyPath, window, cx)
            }))
            .on_action(cx.listener(|this, _: &CopyRelativePath, window, cx| {
                this.files_key_action(
                    crate::context_menu::MenuAction::CopyRelativePath,
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &TrashSelected, window, cx| {
                this.files_key_action(crate::context_menu::MenuAction::Trash, window, cx)
            }))
            .on_action(cx.listener(|this, _: &PutBack, _, cx| this.put_back_trashed(cx)))
            .on_action(
                cx.listener(|this, _: &crate::workspace_menu::ShowMenu, window, cx| {
                    this.files_show_menu(window, cx)
                }),
            )
            .children(header)
            .children(filter)
            .child(div().flex_1().min_h(px(0.0)).w_full().children(body));
        match &files.focus {
            Some(focus) => panel.track_focus(focus).into_any_element(),
            None => panel.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests;
