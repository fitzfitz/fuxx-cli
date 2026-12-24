//! After a fresh Gateway session (a resume replays what was missed; a fresh one doesn't), what was sent in the
//! paired channel and its open threads since the last message fuxx saw is read over REST: oldest first, nothing at
//! or before `after`, read by the same rules as live messages, a page of 100 at a time; a deleted thread is skipped (the core then applies its 10-minute rule).

use crate::discord::read::{Seen, incoming_of};
use crate::discord::rest::{Rest, json_of};
use crate::discord::wire::Snowflake;
use crate::{Incoming, RemoteError};

/// Messages Discord gives per page.
const PAGE: usize = 100;
/// At most this many pages per place (the core drops what's older than 10 minutes anyway).
const PAGES_MAX: usize = 10;

/// Messages after `after` (a message id) in each of `places`, each with its id (the poll's cursor moves to the newest).
pub(crate) fn catch_up(
    rest: &impl Rest,
    places: &[i64],
    after: u64,
    at: &Seen,
) -> Result<Vec<(u64, Incoming)>, RemoteError> {
    let mut found: Vec<(u64, Incoming)> = Vec::new();
    for place in places {
        let mut from = after;
        for _ in 0..PAGES_MAX {
            let path = format!("/channels/{place}/messages?after={from}&limit={PAGE}");
            let answer = match json_of(rest.call("GET", &path, None, None)?, "Read Message History")
            {
                Ok(answer) => answer,
                // A thread deleted while fuxx was away: the others are still read (the paired channel's own loss
                // isn't skipped).
                Err(RemoteError::ThreadGone) if at.paired_channel != u64::try_from(*place).ok() => {
                    break;
                }
                Err(e) => return Err(e),
            };
            let page = answer.as_array().map(Vec::as_slice).unwrap_or_default();
            let mut newest = None;
            for message in page {
                let Some(id) = serde_json::from_value::<Snowflake>(message["id"].clone())
                    .ok()
                    .filter(|id| id.0 > from)
                else {
                    continue;
                };
                newest = newest.max(Some(id.0));
                if let Some(read) = incoming_of("MESSAGE_CREATE", message, at) {
                    found.push((id.0, read.incoming));
                }
            }
            // A full page may have more after it; a short one is the last.
            match newest {
                Some(newest) if page.len() == PAGE => from = newest,
                _ => break,
            }
        }
    }
    found.sort_by_key(|(id, _)| *id);
    Ok(found)
}

#[cfg(test)]
#[path = "catch_up_tests.rs"]
mod tests;
