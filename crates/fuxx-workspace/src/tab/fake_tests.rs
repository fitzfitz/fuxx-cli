//! Two tab kinds for the tab module's tests: one the registry makes (its data, a path and a flag, saved like a real
//! kind's; its view), one the host seats (its data a seat's number, saved as its place in the file); and their host.

use gpui::{Context, FocusHandle, Focusable, IntoElement, Render, Window, div};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Close, Fields, RenderPolicy, SaveSink, TabData, TabHost, TabItem};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct FakeData {
    pub(super) path: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) wide: bool,
}

impl TabData for FakeData {
    fn kind(&self) -> &'static str {
        <FakeView>::KIND
    }

    fn save(&self, _sink: &mut SaveSink) -> Option<Fields> {
        Some(super::fields_of(self))
    }

    fn clone_box(&self) -> Box<dyn TabData> {
        Box::new(self.clone())
    }

    fn eq_dyn(&self, other: &dyn TabData) -> bool {
        super::data_as::<Self>(other) == Some(self)
    }
}

/// `FakeData` read back from a saved map.
pub(super) fn load(map: &Map<String, Value>) -> Option<Box<dyn TabData>> {
    let data: FakeData = serde_json::from_value(Value::Object(map.clone())).ok()?;
    Some(Box::new(data))
}

/// A kind its host seats: tab data that names something the host already runs, shown by one tab at most.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SeatData(pub(super) u64);

/// Where each seat is in the saved file, filled by the host before the tabs save (one not there isn't saved).
#[derive(Default)]
pub(super) struct SeatPlaces(pub(super) std::collections::HashMap<u64, usize>);

#[derive(Serialize, Deserialize)]
struct SavedSeat {
    place: usize,
}

impl TabData for SeatData {
    fn kind(&self) -> &'static str {
        "seat"
    }

    fn save(&self, sink: &mut SaveSink) -> Option<Fields> {
        let place = *sink.slot::<SeatPlaces>().0.get(&self.0)?;
        Some(super::fields_of(&SavedSeat { place }))
    }

    fn unique(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn TabData> {
        Box::new(self.clone())
    }

    fn eq_dyn(&self, other: &dyn TabData) -> bool {
        super::data_as::<Self>(other) == Some(self)
    }
}

/// Whether a saved seat's fields read.
pub(super) fn seat_reads(fields: &Fields) -> bool {
    serde_json::from_value::<SavedSeat>(Value::Object(fields.clone())).is_ok()
}

/// The fake kind's view; `KEEP`: its kind keeps a closed one alive (as the browser's).
pub(super) struct FakeView<const KEEP: bool = false> {
    pub(super) focus: FocusHandle,
    pub(super) shown: bool,
    pub(super) split: bool,
}

impl<const KEEP: bool> FakeView<KEEP> {
    pub(super) fn new(focus: FocusHandle) -> Self {
        Self {
            focus,
            shown: false,
            split: false,
        }
    }
}

impl<const KEEP: bool> Render for FakeView<KEEP> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl<const KEEP: bool> Focusable for FakeView<KEEP> {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl<const KEEP: bool> TabItem for FakeView<KEEP> {
    const KIND: &'static str = "fake";

    const CLOSE: Close = if KEEP { Close::KeepAlive } else { Close::Drop };

    fn render_policy(&self) -> RenderPolicy {
        RenderPolicy::Live
    }

    fn on_shown(&mut self, _: &mut Context<Self>) {
        self.shown = true;
    }

    fn placed(&mut self, split: bool, _: &mut Context<Self>) -> bool {
        std::mem::replace(&mut self.split, split) != split
    }
}

/// The host the tests register with: what the chrome shows is the tab's title.
pub(super) struct FakeHost {
    pub(super) titles: Vec<String>,
}

impl TabHost for FakeHost {
    type Facts = String;
}
