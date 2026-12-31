//! The text of a script the page has, read for fuxx's world in it (`fuxxRead` in `cdp/world.js`), which looks up where in
//! your code something is. Must not: read what the page itself couldn't.

use fuxx_base::text::from_base64;
use serde_json::{Value, json};

use super::Inner;

/// How much of a script's text is read at once, and at most.
const READ_AT_ONCE: usize = 1024 * 1024;
const READ_MOST: usize = 20 * READ_AT_ONCE;

impl Inner {
    /// fuxx's world needs the text at `url`: as the page has it, else as its rules let it be read.
    pub(super) fn reads(&self, id: u64, url: &str) {
        let frame = self
            .target
            .borrow()
            .as_ref()
            .map(|(frame, _)| frame.clone());
        let params = json!({ "frameId": frame, "url": url });
        let this = self.this.clone();
        self.call("Page.getResourceContent", params.clone(), move |had| {
            let Some(page) = this.upgrade() else { return };
            match had {
                Ok(had) if had["base64Encoded"] == json!(false) => {
                    page.has_read(id, had["content"].as_str().map(str::to_string));
                }
                _ => page.fetches(id, params),
            }
        });
    }

    fn fetches(&self, id: u64, mut params: Value) {
        params["options"] = json!({ "disableCache": false, "includeCredentials": true });
        let this = self.this.clone();
        self.call("Network.loadNetworkResource", params, move |answer| {
            let Some(page) = this.upgrade() else { return };
            let resource = answer.map(|mut a| a["resource"].take()).unwrap_or_default();
            let found = resource["httpStatusCode"].as_u64().unwrap_or(200) < 400;
            match resource["stream"].as_str().filter(|_| found) {
                Some(stream) => page.reads_on(id, stream.to_string(), Vec::new()),
                None => page.has_read(id, None),
            }
        });
    }

    fn reads_on(&self, id: u64, stream: String, mut so_far: Vec<u8>) {
        let part = json!({ "handle": stream, "size": READ_AT_ONCE });
        let this = self.this.clone();
        self.call("IO.read", part, move |part| {
            let Some(page) = this.upgrade() else { return };
            let part = part.unwrap_or_default();
            let data = part["data"].as_str().unwrap_or_default();
            if part["base64Encoded"] == json!(true) {
                so_far.extend(from_base64(data).unwrap_or_default());
            } else {
                so_far.extend(data.as_bytes());
            }
            if part["eof"] == json!(false) && so_far.len() < READ_MOST {
                return page.reads_on(id, stream, so_far);
            }
            page.tell("IO.close", json!({ "handle": stream }));
            let whole = part["eof"] == json!(true);
            page.has_read(id, whole.then(|| String::from_utf8_lossy(&so_far).into()));
        });
    }

    fn has_read(&self, id: u64, text: Option<String>) {
        let world = self.model.borrow().world(true).map(str::to_string);
        if let Some(world) = world {
            let has = json!({
                "functionDeclaration": "(id, text) => globalThis.fuxxHas(id, text)",
                "arguments": [{ "value": id }, { "value": text }],
                "uniqueContextId": world,
            });
            self.tell("Runtime.callFunctionOn", has);
        }
    }
}
