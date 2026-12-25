//! What a chat link drags out of fuxx (chore 42): the app knows where its links go
//! (`md_preview::link_target`); the kit drags what it is given (`fuxx_ui::platform::drag_out`).

use std::path::Path;

use fuxx_ui::platform::drag_out::DragOut;

use crate::md_preview::{LinkTarget, link_target};

/// What link `url`, in a chat whose agent works in `cwd`, drags out: a web or mail address, or
/// a file that is one on disk; nothing for a heading, another scheme, or a file that isn't there.
pub(super) fn drag_out_of(cwd: &Path, url: &str) -> Option<DragOut> {
    match link_target(cwd, url) {
        LinkTarget::Web(url) => Some(DragOut::Url(url)),
        LinkTarget::File(path, _) if path.is_file() => Some(DragOut::File(path)),
        _ => None,
    }
}

#[cfg(test)]
#[path = "drag_link_tests.rs"]
mod tests;
