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
        FakeView::KIND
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

pub(super) struct FakeView {
    pub(super) focus: FocusHandle,
    pub(super) keep: bool,
    pub(super) closed: bool,
    pub(super) shown: bool,
}

impl FakeView {
    pub(super) fn new(focus: FocusHandle, keep: bool) -> Self {
        Self {
            focus,
            keep,
            closed: false,
            shown: false,
        }
    }
}

impl Render for FakeView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl Focusable for FakeView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TabItem for FakeView {
    const KIND: &'static str = "fake";

    fn render_policy(&self) -> RenderPolicy {
        RenderPolicy::Live
    }

    fn on_close(&mut self, _: &mut Context<Self>) -> Close {
        self.closed = true;
        if self.keep {
            Close::KeepAlive
        } else {
            Close::Drop
        }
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
