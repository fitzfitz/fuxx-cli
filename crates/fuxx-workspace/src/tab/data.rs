//! A tab's data in the layout: what its kind needs to show it again and to save it (a file's path and mode, a page's
//! address). The layout keeps it, so saving is a function of the layout alone and a tab never drawn saves exactly what
//! it was given. Must not: hold a view or anything GPUI; a kind reads its own data back with `data_as`.

use std::any::Any;
use std::fmt::Debug;

use super::{Fields, SaveSink};

/// One tab's data, owned by its kind.
pub trait TabData: Any + Debug {
    /// The kind's name, as the saved file writes it (`"file"`, …).
    fn kind(&self) -> &'static str;
    /// Its fields for the saved file, in the order the file writes them (`kind` goes first, added by `SavedTab`);
    /// what the kind writes outside its tab goes in `sink`. None: the tab is left out of the file (a terminal with no
    /// saved session).
    fn save(&self, sink: &mut SaveSink) -> Option<Fields>;
    /// Only one tab may show this (a terminal: one running program, one view of it). The default: any number may (a
    /// file, a page).
    fn unique(&self) -> bool {
        false
    }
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

/// `TabData` for a kind whose data is exactly its saved fields (`Clone + PartialEq + Debug + Serialize`): it saves as
/// serde writes it and writes nothing outside its tab. `$kind`: the kind's name; `saved`: whether a tab is saved at all
/// (each is, unless given). Read it back with `load_as`.
#[macro_export]
macro_rules! serde_tab_data {
    ($ty:ty, $kind:expr) => {
        $crate::serde_tab_data!($ty, $kind, saved: |_| true);
    };
    ($ty:ty, $kind:expr, saved: $saved:expr) => {
        impl $crate::tab::TabData for $ty {
            fn kind(&self) -> &'static str {
                $kind
            }

            fn save(
                &self,
                _sink: &mut $crate::tab::SaveSink,
            ) -> ::std::option::Option<$crate::tab::Fields> {
                let saved: fn(&Self) -> bool = $saved;
                saved(self).then(|| $crate::tab::fields_of(self))
            }

            fn clone_box(&self) -> ::std::boxed::Box<dyn $crate::tab::TabData> {
                ::std::boxed::Box::new(::std::clone::Clone::clone(self))
            }

            fn eq_dyn(&self, other: &dyn $crate::tab::TabData) -> bool {
                $crate::tab::data_as::<Self>(other) == ::std::option::Option::Some(self)
            }
        }
    };
}
