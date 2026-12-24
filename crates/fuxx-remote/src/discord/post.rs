//! A post's body on Discord: the text as written (Discord renders markdown), at most 2000 characters; buttons as
//! action rows (at most 5 buttons a row, 5 rows; past that the text says "(more options at the Mac)"); and never a
//! ping (`allowed_mentions` parses nothing, so `@everyone` or a mention in agent output notifies nobody).

use crate::{Button, tap_data};
use serde_json::{Value, json};

pub(crate) const MORE: &str = "(more options at the Mac)";
const CONTENT_MAX: usize = 2000;
const ROW_MAX: usize = 5;
const ROWS_MAX: usize = 5;
const LABEL_MAX: usize = 80;

/// No mention in a body notifies anyone.
pub(crate) fn no_pings() -> Value {
    json!({"parse": []})
}

/// A message's body: content, buttons (a thread's link opens it in `server`) and no pings.
pub(crate) fn message(text: &str, buttons: &[Vec<Button>], server: u64) -> Value {
    let (rows, cut) = rows(buttons, server);
    let content = if cut {
        format!("{}\n\n{MORE}", fit(text, CONTENT_MAX - MORE.len() - 2))
    } else {
        fit(text, CONTENT_MAX)
    };
    json!({"content": content, "components": rows, "allowed_mentions": no_pings()})
}

/// `text` within `max` characters (cut with "…").
pub(crate) fn fit(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.into();
    }
    let mut cut: String = text.chars().take(max - 1).collect();
    cut.push('…');
    cut
}

/// The core's rows as Discord's: each split into rows of 5; when that is more than 5 rows, all buttons packed 5 a
/// row; at most 5 rows, and when some must go, the core's last row stays (a multi-pick's Done). Whether any button
/// was left out.
fn rows(buttons: &[Vec<Button>], server: u64) -> (Vec<Value>, bool) {
    let mut rows = split(buttons);
    if rows.len() > ROWS_MAX {
        rows = packed(buttons);
    }
    let cut = rows.len() > ROWS_MAX;
    if let (true, Some((last, rest))) = (cut, buttons.split_last()) {
        let room = (ROWS_MAX * ROW_MAX).saturating_sub(last.len());
        let kept: Vec<&Button> = rest.iter().flatten().take(room).chain(last).collect();
        rows = kept.chunks(ROW_MAX).map(<[&Button]>::to_vec).collect();
    }
    let rows = rows
        .into_iter()
        .take(ROWS_MAX)
        .map(
            |row| json!({"type": 1, "components": row.into_iter().map(|b| button(b, server)).collect::<Vec<_>>()}),
        )
        .collect();
    (rows, cut)
}

/// Each row split into rows of 5.
fn split(rows: &[Vec<Button>]) -> Vec<Vec<&Button>> {
    rows.iter()
        .flat_map(|row| row.chunks(ROW_MAX).map(|chunk| chunk.iter().collect()))
        .collect()
}

/// All buttons packed 5 a row.
fn packed(rows: &[Vec<Button>]) -> Vec<Vec<&Button>> {
    let all: Vec<&Button> = rows.iter().flatten().collect();
    all.chunks(ROW_MAX).map(<[&Button]>::to_vec).collect()
}

fn button(b: &Button, server: u64) -> Value {
    match b {
        Button::Tap {
            label,
            card,
            choice,
        } => {
            json!({"type": 2, "style": 2, "label": fit(label, LABEL_MAX), "custom_id": tap_data(*card, *choice)})
        }
        Button::Thread { label, thread } => {
            json!({"type": 2, "style": 5, "label": fit(label, LABEL_MAX),
            "url": format!("https://discord.com/channels/{server}/{}", thread.0)})
        }
    }
}
