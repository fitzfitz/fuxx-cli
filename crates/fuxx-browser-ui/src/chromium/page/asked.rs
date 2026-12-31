//! What only Chromium can be asked of a page (Browser 3): a request in full, and the page as on another screen.
//! Must not: word an answer, or hide what is secret in one (`fuxx_browser::cdp::network`).

use serde_json::{Value, json};

use fuxx_browser::cdp::network::Entry;
use fuxx_browser::device::Device;

use super::{Inner, Look};
use crate::answers::{Slot, answer, answer_from};

/// How large the page is, and how close it is looked at.
pub(super) const METRICS: &str = "Emulation.setDeviceMetricsOverride";
/// A finger is on the screen of a phone; as many as a hand has.
const TOUCHES: u32 = 5;

impl Inner {
    /// The request `number` in full: what was sent with it, then what came back, then both without their secrets.
    pub(super) fn gives_request(&self, number: u64, slot: Slot<Value>) {
        let entry = self.network.borrow().find(number).cloned();
        let Some(entry) = entry else {
            let none = format!("no request {number} (see network; the last 200 are kept)");
            return answer(&slot, Err(none));
        };
        let Some(id) = entry.posted_of().map(str::to_string) else {
            return self.gives_body(entry, None, slot);
        };
        let this = self.this.clone();
        let asks = json!({ "requestId": id });
        self.call("Network.getRequestPostData", asks, move |posted| {
            let Some(page) = this.upgrade() else { return };
            let posted = posted.ok().filter(|p| p["base64Encoded"] != true);
            let posted = posted.and_then(|p| p["postData"].as_str().map(str::to_string));
            page.gives_body(entry, posted, slot);
        });
    }

    fn gives_body(&self, entry: Entry, posted: Option<String>, slot: Slot<Value>) {
        let id = entry.body_of().map(str::to_string);
        let gives = move |body| {
            answer_from(&slot, move || {
                serde_json::to_value(entry.exchange(posted, body)).map_err(|e| e.to_string())
            });
        };
        match id {
            Some(id) => {
                let asks = json!({ "requestId": id });
                self.call("Network.getResponseBody", asks, gives);
            }
            None => gives(Err("there is none".to_string())),
        }
    }

    /// The page is as on `device` from now on, whatever its tab's size (none: that size again).
    pub(super) fn takes_device(&self, device: Option<Device>, slot: Slot<Value>) {
        if self.guest {
            let theirs = "another program opened this page, and its size is that program's";
            return answer(&slot, Err(theirs.to_string()));
        }
        self.device.set(device);
        self.touches();
        self.call(METRICS, self.metrics(), move |laid| {
            answer(&slot, laid.map(|_| json!(device)));
        });
        self.streams_anew();
    }

    pub(super) fn touches(&self) {
        let touch = self.device.get().is_some_and(|d| d.touch);
        let mut params = json!({ "enabled": touch });
        if touch {
            params["maxTouchPoints"] = TOUCHES.into();
        }
        self.tell("Emulation.setTouchEmulationEnabled", params);
    }

    pub(super) fn metrics(&self) -> Value {
        metrics(
            self.look.get(),
            self.device.get(),
            self.chromium.setup().scale,
        )
    }
}

/// `scale`: how many pixels a point has on fuxx's screen.
fn metrics(look: Look, device: Option<Device>, scale: f64) -> Value {
    if let Some(device) = device {
        // A screen of its own: what the zoom changes is only how large it is seen.
        return json!({
            "width": device.width,
            "height": device.height,
            "deviceScaleFactor": device.scale,
            "mobile": device.touch,
        });
    }
    let css = |points: f64| (points / look.zoom).round().max(1.0);
    json!({
        "width": css(look.size.0),
        "height": css(look.size.1),
        "deviceScaleFactor": scale * look.zoom,
        "mobile": false,
    })
}

#[cfg(test)]
#[path = "asked_tests.rs"]
mod tests;
