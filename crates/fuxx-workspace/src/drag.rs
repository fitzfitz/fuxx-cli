//! Paths being dragged inside the window, whoever drags them (the Files tree) and whatever takes them (a tab's pill, a
//! terminal, an agent's box). Must not: know who does either.

use std::path::PathBuf;

/// One dragged path, and whether it is a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraggedPath {
    pub path: PathBuf,
    pub is_dir: bool,
}

/// What a drag of paths carries.
#[derive(Clone, Debug)]
pub struct PathDrag {
    pub paths: Vec<DraggedPath>,
}

/// Paths dropped on something: dragged inside the window (what each is, known), or from another app (Finder's: only
/// where they are).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathDrop {
    Tree(Vec<DraggedPath>),
    External(Vec<PathBuf>),
}
