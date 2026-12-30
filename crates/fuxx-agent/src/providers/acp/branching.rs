//! Your messages' ids in a Native tab that can go back: `<session>/<cursor>`, the conversation the message is in and
//! where it is cut; no cursor for the first. The conversation is in the id because a rewind goes on in a new one, where
//! the old cursors mean nothing: the messages it kept still branch from the one they came from. Owns: that id. Must
//! not: read a cursor.

use crate::providers::{BranchPoint, Past};
use std::collections::HashMap;

pub(super) fn message_id(session: &str, cursor: Option<&str>) -> String {
    format!("{session}/{}", cursor.unwrap_or_default())
}

/// Where message `id` is cut.
pub(super) fn point(id: &str) -> Result<BranchPoint, String> {
    let (session, cursor) = id
        .split_once('/')
        .filter(|(session, _)| !session.is_empty())
        .ok_or("That message isn't in the agent's record")?;
    Ok(BranchPoint {
        message: id.to_string(),
        parent: (!cursor.is_empty()).then(|| cursor.to_string()),
        from: Some(session.to_string()),
    })
}

/// A replay's messages under the ids they can be cut by (`cuts`: by the agent's own message id): the first piece of
/// each; the others, and a message with no known place, have none.
pub(super) fn name_past(past: &mut [Past], mut cuts: HashMap<String, String>) {
    for piece in past {
        if let Past::You { id, .. } = piece {
            *id = id.take().and_then(|wire| cuts.remove(&wire));
        }
    }
}
