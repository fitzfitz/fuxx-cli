//! A tab's data in the layout: what its kind needs to show it again and to save it (a file's path and mode, a page's
//! address). The layout keeps it, so saving is a function of the layout alone and a tab never drawn saves exactly what
//! it was given. Must not: hold a view or anything GPUI; a kind reads its own data back with `data_as`.

use std::any::Any;
use std::fmt::Debug;

use serde_json::{Map, Value};

use super::SaveSink;

/// One tab's data, owned by its kind.
pub trait TabData: Any + Debug {
    /// The kind's name, as the saved file writes it (`"file"`, …).
    fn kind(&self) -> &'static str;
    /// Its fields for the saved file, in the order the file writes them (`kind` goes first, added by `SavedTab`);
    /// what the kind writes outside its tab goes in `sink`.
    fn save(&self, sink: &mut SaveSink) -> Map<String, Value>;
    fn clone_box(&self) -> Box<dyn TabData>;
    fn eq_dyn(&self, other: &dyn TabData) -> bool;
}

/// `data` as its kind's own type, if it is that type.
pub fn data_as<T: TabData>(data: &dyn TabData) -> Option<&T> {
    (data as &dyn Any).downcast_ref::<T>()
}

/// `data` as its kind's own type, to change in place, if it is that type.
pub fn data_as_mut<T: TabData>(data: &mut dyn TabData) -> Option<&mut T> {
    (data as &mut dyn Any).downcast_mut::<T>()
}

impl Clone for Box<dyn TabData> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

impl PartialEq for dyn TabData {
    fn eq(&self, other: &Self) -> bool {
        self.eq_dyn(other)
    }
}

impl Eq for dyn TabData {}
