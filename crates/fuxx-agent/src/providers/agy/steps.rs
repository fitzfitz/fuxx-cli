//! agy's task list (M11bj): its `update_steps` tool's steps, read as agy's own profile reads them over ACP
//! (`fuxx_acp::profiles::agy::steps`), and only from a step that is DONE: agy 1.5.30's print mode denies the tool
//! (`ERROR`), and a list that didn't take isn't shown.

use serde_json::Value;

use crate::providers::TodoItem;

/// The list a DONE `update_steps` step's parameters carry.
pub(super) fn list(params: &Value) -> Option<Vec<TodoItem>> {
    let steps = fuxx_acp::profiles::agy::steps(params)?;
    Some(steps.into_iter().map(TodoItem::from).collect())
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;
