//! A `browser.*` answer as a tool's result, the same from both tool servers (`fuxx mcp`, `fuxx tab-tools`): its text, and
//! for a screenshot the picture itself. Must not: word an answer (`fuxx_browser::answer` does).

use fuxx_base::text::base64;
use fuxx_browser::answer;
use serde_json::{Value, json};

use super::server::tool_result;

/// The largest picture sent, in bytes: an agent's own service refuses one over 5 MB of base64.
const MAX_PICTURE: usize = 3_600_000;

/// `result`, what fuxx answered to `method`, for the agent.
pub(crate) fn result(method: &str, result: &Value) -> Value {
    let text = answer::text(method, result);
    let picture = (method == "browser.screenshot")
        .then(|| std::fs::read(result["path"].as_str()?).ok())
        .flatten();
    match picture {
        Some(png) if png.len() <= MAX_PICTURE => {
            let mut sent = tool_result(text, false);
            if let Some(content) = sent["content"].as_array_mut() {
                content.push(
                    json!({ "type": "image", "data": base64(&png), "mimeType": "image/png" }),
                );
            }
            sent
        }
        Some(_) => tool_result(format!("{text} (too large to show here)"), false),
        // Nothing to say still tells the agent it worked.
        None if text.is_empty() => tool_result("ok".into(), false),
        None => tool_result(text, false),
    }
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
