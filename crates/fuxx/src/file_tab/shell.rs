//! The file tab in the workspace: opening, previewing, closing and showing file tabs (M11g, M11t). Must not: draw a
//! file tab (the view does) or know another tab kind.

use super::*;

impl Workspace {
    /// Open file `path` in the focused pane in `mode` (Files: Plain; Changes: Diff): the pane's
    /// tab that already shows it (in either mode, now in `mode`), else a new tab at the end of
    /// its bar. It is shown and takes the keyboard.
    pub(crate) fn open_file_tab(
        &mut self,
        path: PathBuf,
        mode: FileMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pane) = self.model.focused_pane() else {
            return;
        };
        let Some(opened) = self.model.open_file(pane, path.clone(), mode) else {
            return;
        };
        self.sync();
        match self.file_tabs.get(&opened.tab) {
            Some(view) => view.update(cx, |view, cx| view.set_mode(mode, None, cx)),
            None => self.make_file_tab(opened.tab, path, mode, window, cx),
        }
        self.save();
        self.activate(window, cx);
        cx.notify();
    }

    /// Preview file `path` in the focused pane in `mode` (M11t: a single click in Files or
    /// Changes): the pane's tab that shows it, else its preview tab now showing it (a new view
    /// for the new file), else a new preview tab. It is shown and takes the keyboard.
    pub(crate) fn preview_file_tab(
        &mut self,
        path: PathBuf,
        mode: FileMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pane) = self.model.focused_pane() else {
            return;
        };
        let Some(opened) = self.model.preview_file(pane, path.clone(), mode) else {
            return;
        };
        self.sync();
        match self.file_tabs.get(&opened.tab) {
            Some(view) if view.read(cx).path == path => {
                view.update(cx, |view, cx| view.set_mode(mode, None, cx))
            }
            _ => self.make_file_tab(opened.tab, path, mode, window, cx),
        }
        self.save();
        self.activate(window, cx);
        cx.notify();
    }

    /// Keep tab `tab`: no longer its pane's preview (M11t: a double click on its title).
    pub(crate) fn pin_tab(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if self.model.pin(tab) {
            cx.notify();
        }
    }

    /// Close file tab `tab` (its ×, ⌘W, its menu): its view goes (`sync`), and the focused tab
    /// takes the keyboard as after any close; with nothing left, the window.
    pub(crate) fn close_file_tab(
        &mut self,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.close_tab(tab).is_none() {
            return;
        }
        if let Some(menu) = &self.pane_tab_menu
            && menu.tab == tab
        {
            self.pane_tab_menu = None;
        }
        self.sync();
        self.save();
        if self.all_gone() {
            let conns = self.subscribers.clone();
            self.quit_after_flush(conns, None, window, cx);
            return;
        }
        self.activate(window, cx);
    }

    /// Every file tab of the model has its view (a restored one, one dragged in). A new view
    /// for the focused tab takes the keyboard.
    pub(crate) fn ensure_file_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let missing: Vec<(TabId, PathBuf, FileMode)> = self
            .model
            .workspaces()
            .iter()
            .flat_map(|w| &w.panes)
            .flat_map(|p| &p.tabs)
            .filter(|t| !self.file_tabs.contains_key(&t.id))
            .filter_map(|t| match &t.kind {
                TabKind::File { path, mode } => Some((t.id, path.clone(), *mode)),
                TabKind::Terminal(_) | TabKind::Browser { .. } | TabKind::Agent { .. } => None,
            })
            .collect();
        let focused = self.model.focused_tab();
        let mut focus_it = false;
        for (tab, path, mode) in missing {
            self.make_file_tab(tab, path, mode, window, cx);
            focus_it |= Some(tab) == focused;
        }
        if focus_it {
            self.focus_active(window, cx);
        }
    }

    /// The view for file tab `tab`, showing `path` in `mode`.
    fn make_file_tab(
        &mut self,
        tab: TabId,
        path: PathBuf,
        mode: FileMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let frozen = self.places.frozen;
        let preview = self.model.md_preview(tab);
        let side_by_side = self.model.side_by_side(tab);
        let view = cx.new(|cx| {
            let mut view = FileTab::new(path, mode, window, cx);
            view.frozen = frozen;
            view.preview = preview;
            view.side_by_side = side_by_side;
            view
        });
        // A missing file's Close button closes its tab; a new mode is the model's, saved.
        cx.subscribe_in(
            &view,
            window,
            move |this, _, event, window, cx| match event {
                FileTabEvent::Close => this.close_file_tab(tab, window, cx),
                FileTabEvent::Mode(mode) => {
                    // Switched File ↔ Diff by hand: kept, no longer a preview (M11t); its
                    // title in the (cached, M11p) tab bar is upright now.
                    this.pin_tab(tab, cx);
                    if this.model.set_file_mode(tab, *mode) {
                        this.save();
                    }
                }
                // M11ac: Preview turned on or off by hand: kept as well, and saved.
                FileTabEvent::Preview(on) => {
                    this.pin_tab(tab, cx);
                    if this.model.set_md_preview(tab, *on) {
                        this.save();
                    }
                }
                // M11ah: side by side turned on or off: kept per tab, and saved.
                FileTabEvent::SideBySide(on) => {
                    this.pin_tab(tab, cx);
                    if this.model.set_side_by_side(tab, *on) {
                        this.save();
                    }
                }
                // M11ag: the selection's code, a chip in an agent tab's box.
                FileTabEvent::Ask(code) => this.ask_code(tab, code.clone(), window, cx),
                FileTabEvent::OpenLink(url) => this.open_link(tab, url, window, cx),
                FileTabEvent::ContextMenu {
                    at,
                    selection,
                    code,
                    link,
                } => {
                    let target = this
                        .model
                        .locate(tab)
                        .and_then(|(ws, _)| {
                            crate::workspace_menu::add_target_label(this.ask_target(ws, cx))
                        })
                        .filter(|_| code.is_some());
                    let entries = crate::context_menu::text_menu(
                        !selection.is_empty(),
                        link.as_deref(),
                        target,
                    );
                    let from = crate::workspace_menu::MenuFrom::FileTab {
                        tab,
                        selection: selection.clone(),
                        code: code.clone(),
                    };
                    this.open_context_menu(from, entries, *at, window, cx);
                }
                FileTabEvent::OpenFile(path, part) => {
                    this.open_file_tab(path.clone(), FileMode::Plain, window, cx);
                    // M11ai: a Markdown file's heading: its Preview on (saved, as by hand),
                    // at that heading.
                    if let Some(part) = part {
                        this.open_in_preview(path, Some(part.clone()), cx);
                    }
                }
            },
        )
        .detach();
        self.file_tabs.insert(tab, view);
        self.tell_ask_targets(cx);
    }

    /// The tab just opened on Markdown file `path` (the focused one) shows its Preview, saved
    /// as a hand choice is, at heading `part` (M11ai); with no heading, where it is (chore 38:
    /// an answered plan's Show plan).
    pub(crate) fn open_in_preview(
        &mut self,
        path: &Path,
        part: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.model.focused_tab() else {
            return;
        };
        let Some(view) = self.file_tabs.get(&tab).cloned() else {
            return;
        };
        if view.read(cx).path != path {
            return;
        }
        if self.model.set_md_preview(tab, true) {
            self.save();
        }
        view.update(cx, |view, cx| {
            view.show_anchor(part.unwrap_or_default(), cx)
        });
    }

    /// Tell each file tab whether it's on screen (the shown tab of a pane of the focused
    /// workspace): only those watch their file. Each frame (`render`), so showing the window
    /// again starts their polls.
    pub(crate) fn show_file_tabs(&self, cx: &mut Context<Self>) {
        let shown: Vec<TabId> = self
            .shown_layout()
            .map(|tree| tree.leaves())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|pane| Some(self.model.pane(pane)?.active))
            .collect();
        for (tab, view) in &self.file_tabs {
            let on = shown.contains(tab);
            // M11af: its workspace, for guessing whose change it was.
            let ws = self.model.locate(*tab).map(|(ws, _)| ws);
            view.update(cx, |view, cx| {
                view.set_workspace(ws);
                view.set_shown(on, cx);
            });
        }
    }

    /// The file tab the focused pane shows, if it shows one.
    pub(crate) fn focused_file_tab(&self) -> Option<&Entity<FileTab>> {
        self.file_tabs.get(&self.model.focused_tab()?)
    }

    /// The file tab pane `pane` shows, if it shows one.
    pub(crate) fn pane_file_tab(&self, pane: PaneId) -> Option<Entity<FileTab>> {
        self.file_tabs.get(&self.model.pane(pane)?.active).cloned()
    }
}
