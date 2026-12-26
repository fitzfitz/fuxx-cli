//! A tab as the saved file writes it: `{"kind": …, …its kind's fields}`, and the sink a kind writes to outside its
//! tab (the terminal kind's `sessions` list). Must not: know a kind's fields; they stay its own.

use std::any::{Any, TypeId};
use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::TabData;

/// A saved tab's fields, its kind's own.
pub type Fields = Map<String, Value>;

/// `value`'s fields as serde writes them (in its fields' order); none when it isn't a struct.
pub fn fields_of(value: &impl Serialize) -> Fields {
    match serde_json::to_value(value) {
        Ok(Value::Object(map)) => map,
        _ => Fields::new(),
    }
}

/// A kind's data read from its saved fields as `T`; none when they don't read.
pub fn load_as<T: TabData + DeserializeOwned>(fields: &Fields) -> Option<Box<dyn TabData>> {
    let data: T = serde_json::from_value(Value::Object(fields.clone())).ok()?;
    Some(Box::new(data))
}

/// One saved tab: its kind, then its kind's fields (flattened, so the file reads as it always has).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedTab {
    pub kind: String,
    #[serde(flatten)]
    pub data: Fields,
}

impl SavedTab {
    /// `data` as saved, writing what its kind adds outside its tab into `sink`; none when its kind leaves it out.
    pub fn from_data(data: &dyn TabData, sink: &mut SaveSink) -> Option<Self> {
        Some(Self {
            kind: data.kind().to_string(),
            data: data.save(sink)?,
        })
    }
}

/// What kinds share with the saved file outside their tabs, one slot per type: what a tab adds while it saves, or what
/// the host puts there for the tabs to read (a terminal's place in the `sessions` list).
#[derive(Default)]
pub struct SaveSink {
    slots: HashMap<TypeId, Box<dyn Any>>,
}

impl SaveSink {
    /// The slot for `T`, made empty the first time.
    pub fn slot<T: Default + 'static>(&mut self) -> &mut T {
        self.slots
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(T::default()))
            .downcast_mut::<T>()
            .expect("a slot holds its own type")
    }

    /// The slot for `T`, taken out (none if no tab filled it).
    pub fn take<T: 'static>(&mut self) -> Option<T> {
        let slot = self.slots.remove(&TypeId::of::<T>())?;
        slot.downcast::<T>().ok().map(|b| *b)
    }
}
