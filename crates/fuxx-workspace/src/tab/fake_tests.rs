//! A tab kind for the tab module's tests: its data (a path and a flag, saved like a real kind's), its view, its host.

use gpui::{Context, FocusHandle, Focusable, IntoElement, Render, Window, div};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Close, RenderPolicy, SaveSink, TabData, TabHost, TabItem};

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

    fn save(&self, _sink: &mut SaveSink) -> Map<String, Value> {
        match serde_json::to_value(self) {
            Ok(Value::Object(map)) => map,
            _ => Map::new(),
        }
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

/// The fake kind's view; `KEEP`: its kind keeps a closed one alive (as the browser's).
pub(super) struct FakeView<const KEEP: bool = false> {
    pub(super) focus: FocusHandle,
    pub(super) shown: bool,
}

impl<const KEEP: bool> FakeView<KEEP> {
    pub(super) fn new(focus: FocusHandle) -> Self {
        Self {
            focus,
            shown: false,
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
}

/// The host the tests register with: what the chrome shows is the tab's title.
pub(super) struct FakeHost {
    pub(super) titles: Vec<String>,
}

impl TabHost for FakeHost {
    type Facts = String;
}
