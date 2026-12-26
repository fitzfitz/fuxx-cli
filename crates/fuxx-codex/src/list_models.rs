//! The models without a thread (M11bk; Codex 0.174.0 and 0.180.0 answer `model/list` before one is started): what fuxx
//! asks once after it updated Codex.

use serde_json::json;

use crate::{menus, one_shot};

/// The lines that ask a one-shot app-server for its models.
pub fn list_models_lines(client_version: &str) -> Vec<String> {
    one_shot::lines("model/list", json!({}), client_version)
}

/// The answer to `list_models_lines`, if `line` is it: the models as a session's menus have them (no skills: they
/// belong to a folder), or Codex's words why not.
pub fn list_models_reply(line: &str) -> Option<Result<fuxx_acp::Catalog, String>> {
    let answer = one_shot::reply(line)?;
    Some(answer.map(|result| {
        let models = menus::models(&result);
        let first = models.iter().find(|m| m.default).or(models.first());
        let model = first.map(|m| m.id.as_str());
        let effort = first.and_then(|m| m.default_effort.as_deref());
        menus::catalog(menus::START_MODE, &models, model, effort, &[])
    }))
}
