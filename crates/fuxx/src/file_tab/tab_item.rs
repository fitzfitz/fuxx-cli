//! The file tab on the tab registry (Arch 3b): its kind's name, how its data loads, how its view is made, and what
//! the chrome shows for it (its file's name and logo; its path as the tooltip). Must not: hold state; the layout keeps
//! the data, the view the rest.

use std::path::PathBuf;

use fuxx_workspace::tab::{Kind, TabData, TabHandle, TabItem, TabRegistry, data_as};
use gpui::{Context, Window};

use super::FileTab;
use super::data::{FileData, load};
use crate::tab_bar::{TabIcon, file_title};
use crate::tab_facts::TabFacts;
use crate::workspace::Workspace;
use fuxx_text::row_map::FileMode;
use fuxx_workspace::model::TabId;

impl TabItem for FileTab {
    const KIND: &'static str = "file";
}

pub(crate) fn register(registry: &mut TabRegistry<Workspace>) {
    registry.register(Kind::new(FileTab::KIND, load, make_view, facts));
}

/// `data` as a file tab's (a file tab's data always is: its kind loaded it), borrowed; none never happens.
fn file(data: &dyn TabData) -> std::borrow::Cow<'_, FileData> {
    data_as::<FileData>(data).map_or_else(
        || std::borrow::Cow::Owned(FileData::new(PathBuf::new(), FileMode::Plain)),
        std::borrow::Cow::Borrowed,
    )
}

fn make_view(
    workspace: &mut Workspace,
    tab: TabId,
    data: &dyn TabData,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Box<dyn TabHandle> {
    Box::new(workspace.make_file_tab(tab, &file(data), window, cx))
}

fn facts(_: &Workspace, _: TabId, data: &dyn TabData) -> TabFacts {
    file_facts(&file(data))
}

/// What the chrome shows for a file tab on `file`: its file's name and logo, its path as the tooltip.
pub(crate) fn file_facts(file: &FileData) -> TabFacts {
    let name = file.path.file_name().unwrap_or_default().to_string_lossy();
    let logo = fuxx_ui::icons::file_icons::logo_for(&name, fuxx_ui::icons::file_icons::Entry::File);
    TabFacts {
        tip: Some(file.path.display().to_string()),
        ..TabFacts::idle(
            file_title(&file.path),
            TabIcon::File(logo),
            crate::palette_items::Focused::File,
        )
    }
}

impl Workspace {
    /// The files open in file tabs, in every workspace (the palette's open files).
    pub(crate) fn open_files(&self) -> Vec<PathBuf> {
        super::data::open_files(&self.model)
    }
}

#[cfg(test)]
#[path = "tab_item_tests.rs"]
mod tests;
