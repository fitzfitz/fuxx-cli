//! Telegram's side, read and written: an update as `Incoming` (words; a tap; a photo, file or sticker, which fuxx
//! doesn't take; an edit; someone joining; the bot added to another chat — service messages and other bots are
//! nothing), and the core's buttons as an inline keyboard.

use crate::{Button, CardId, ChatId, Incoming, Kind, ThreadId, UserId, read_tap_data, tap_data};
use frankenstein::types::{
    CallbackQuery, ChatMember, ChatMemberUpdated, InlineKeyboardButton, InlineKeyboardMarkup,
    MaybeInaccessibleMessage, Message,
};
use frankenstein::updates::{Update, UpdateContent};

/// An update as fuxx takes it; `None` for what it ignores. `bot` is the bot's own id; `paired` the paired group
/// (none while pairing, when the bot is being added to the group that will pair).
pub(crate) fn incoming(update: Update, bot: u64, paired: Option<ChatId>) -> Option<Incoming> {
    match update.content {
        UpdateContent::Message(m) => message(&m, bot),
        UpdateContent::EditedMessage(m) => {
            let mut edited = message(&m, bot).filter(|i| matches!(i.kind, Kind::Text(_)))?;
            edited.kind = Kind::Edited;
            Some(edited)
        }
        UpdateContent::CallbackQuery(q) => Some(tap(*q)),
        UpdateContent::MyChatMember(u) => {
            let elsewhere = paired.is_some_and(|p| p.0 != u.chat.id);
            (elsewhere && arrived(&u)).then(|| member_event(&u, Kind::AddedElsewhere))
        }
        UpdateContent::ChatMember(u) => (arrived(&u) && member_id(&u.new_chat_member) != bot)
            .then(|| member_event(&u, Kind::Joined)),
        _ => None,
    }
}

/// The core's buttons as Telegram's inline keyboard (a thread's link is `t.me/c/{group}/{topic}` in `chat`); `None`
/// for no buttons.
pub(crate) fn keyboard(buttons: &[Vec<Button>], chat: i64) -> Option<InlineKeyboardMarkup> {
    if buttons.is_empty() {
        return None;
    }
    let chat = chat.to_string();
    let short = chat
        .strip_prefix("-100")
        .unwrap_or(chat.trim_start_matches('-'));
    let rows = buttons
        .iter()
        .map(|row| {
            row.iter()
                .map(|b| match b {
                    Button::Tap {
                        label,
                        card,
                        choice,
                    } => InlineKeyboardButton::builder()
                        .text(label.clone())
                        .callback_data(tap_data(*card, *choice))
                        .build(),
                    Button::Thread { label, thread } => InlineKeyboardButton::builder()
                        .text(label.clone())
                        .url(format!("https://t.me/c/{short}/{}", thread.0))
                        .build(),
                })
                .collect()
        })
        .collect();
    Some(
        InlineKeyboardMarkup::builder()
            .inline_keyboard(rows)
            .build(),
    )
}

fn message(m: &Message, bot: u64) -> Option<Incoming> {
    let from = m.from.as_ref().filter(|u| !u.is_bot)?;
    let kind = if let Some(new) = &m.new_chat_members {
        if !new.iter().any(|u| u.id != bot) {
            return None;
        }
        Kind::Joined
    } else if let Some(text) = &m.text {
        Kind::Text(text.clone())
    } else if media(m) {
        Kind::NotText
    } else {
        return None;
    };
    Some(Incoming {
        chat: ChatId(m.chat.id),
        user: UserId(from.id),
        thread: topic_of(m),
        date: m.date,
        threads_on: m.chat.is_forum.unwrap_or(false),
        kind,
    })
}

fn media(m: &Message) -> bool {
    m.photo.is_some()
        || m.document.is_some()
        || m.sticker.is_some()
        || m.voice.is_some()
        || m.video.is_some()
        || m.video_note.is_some()
        || m.audio.is_some()
        || m.animation.is_some()
        || m.contact.is_some()
}

/// A message's topic: only a topic message's thread (a reply in General has a thread id too).
fn topic_of(m: &Message) -> Option<ThreadId> {
    m.is_topic_message
        .unwrap_or(false)
        .then_some(m.message_thread_id)
        .flatten()
        .map(|id| ThreadId(id.into()))
}

fn tap(q: CallbackQuery) -> Incoming {
    let (chat, thread, forum, date) = match &q.message {
        Some(MaybeInaccessibleMessage::Message(m)) => (
            m.chat.id,
            topic_of(m),
            m.chat.is_forum.unwrap_or(false),
            m.date,
        ),
        Some(MaybeInaccessibleMessage::InaccessibleMessage(m)) => (m.chat.id, None, false, m.date),
        None => (0, None, false, 0),
    };
    let (card, choice) = q
        .data
        .as_deref()
        .and_then(read_tap_data)
        .unwrap_or((CardId(0), 0));
    Incoming {
        chat: ChatId(chat),
        user: UserId(q.from.id),
        thread,
        date,
        threads_on: forum,
        kind: Kind::Tap {
            tap: q.id,
            card,
            choice,
        },
    }
}

/// Someone (or the bot) went from outside the chat to in it.
fn arrived(u: &ChatMemberUpdated) -> bool {
    !present(&u.old_chat_member) && present(&u.new_chat_member)
}

fn present(member: &ChatMember) -> bool {
    matches!(
        member,
        ChatMember::Creator(_)
            | ChatMember::Administrator(_)
            | ChatMember::Member(_)
            | ChatMember::Restricted(_)
    )
}

fn member_id(member: &ChatMember) -> u64 {
    match member {
        ChatMember::Creator(m) => m.user.id,
        ChatMember::Administrator(m) => m.user.id,
        ChatMember::Member(m) => m.user.id,
        ChatMember::Restricted(m) => m.user.id,
        ChatMember::Left(m) => m.user.id,
        ChatMember::Kicked(m) => m.user.id,
    }
}

fn member_event(u: &ChatMemberUpdated, kind: Kind) -> Incoming {
    Incoming {
        chat: ChatId(u.chat.id),
        user: UserId(u.from.id),
        thread: None,
        date: u.date,
        threads_on: u.chat.is_forum.unwrap_or(false),
        kind,
    }
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
