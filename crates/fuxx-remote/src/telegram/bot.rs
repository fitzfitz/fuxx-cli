//! One bot, one group: the calls fuxx makes. Checking the group (the bot is an admin with Manage topics; nobody is
//! in it but you and the bot), dropping what waited while fuxx was off, long-polling for updates (with the server's
//! clock), leaving other chats, setting or clearing the group's `/` menu, and running each `Out` (texts formatted as Telegram HTML, plain if refused). A post with a file goes as a document from a private
//! scratch folder, removed right after.

use crate::telegram::html::{html, plain_text, refused_formatting};
use crate::telegram::wire::{incoming, keyboard};
use crate::{CardId, ChatId, Incoming, MessageId, Out, Place, RemoteError, ThreadId};
use frankenstein::ParseMode;
use frankenstein::TelegramApi;
use frankenstein::input_file::InputFile;
use frankenstein::methods::{
    AnswerCallbackQueryParams, CloseForumTopicParams, CreateForumTopicParams,
    DeleteMyCommandsParams, DeleteWebhookParams, EditForumTopicParams, EditMessageCaptionParams,
    EditMessageTextParams, GetChatMemberCountParams, GetChatMemberParams, GetChatParams,
    GetUpdatesParams, LeaveChatParams, ReopenForumTopicParams, SendChatActionParams,
    SendDocumentParams, SendMessageParams, SetMyCommandsParams,
};
use frankenstein::types::{
    AllowedUpdate, BotCommand, BotCommandScope, BotCommandScopeChat, ChatAction, ChatMember,
    InlineKeyboardMarkup, ReplyMarkup,
};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// How long a poll waits for updates (seconds).
const POLL_WAIT: u32 = 25;
const TEXT_MAX: usize = 4096;
const CAPTION_MAX: usize = 1024;

/// An API that knows the time on the server's clock from its last reply.
pub trait Clocked {
    fn server_time(&self) -> Option<u64>;
}

/// A post as sent: its message, and whether it was a file (edited through its caption).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent {
    pub message: MessageId,
    pub file: bool,
    /// Where it went (Discord edits a message by its channel).
    pub to: Place,
}

/// What running an `Out` gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    ThreadMade(ThreadId),
    Posted(Option<CardId>, Sent),
    Nothing,
}

/// A poll's updates, the offset for the next poll, and how far the server's clock is ahead of the Mac's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Polled {
    pub incoming: Vec<Incoming>,
    pub next: i64,
    pub clock_offset: Option<i64>,
}

/// The bot.
pub struct Bot<A> {
    api: A,
    bot_id: u64,
    scratch: PathBuf,
    posts: AtomicU32,
}

impl<A: TelegramApi<Error = RemoteError> + Clocked> Bot<A> {
    /// `scratch` is a folder of fuxx's own for files on their way out.
    pub fn new(api: A, bot_id: u64, scratch: PathBuf) -> Bot<A> {
        Bot {
            api,
            bot_id,
            scratch,
            posts: AtomicU32::new(0),
        }
    }

    pub fn api(&self) -> &A {
        &self.api
    }

    /// The bot's id and username.
    pub fn me(&self) -> Result<(u64, String), RemoteError> {
        let me = self.api.get_me()?.result;
        Ok((me.id, me.username.unwrap_or_default()))
    }

    /// The group is fit to pair: the bot manages its topics, and nobody else is in it.
    pub fn check_group(&self, chat: ChatId) -> Result<(), RemoteError> {
        let member = GetChatMemberParams::builder()
            .chat_id(chat.0)
            .user_id(self.bot_id)
            .build();
        let manages = match self.api.get_chat_member(&member)?.result {
            ChatMember::Creator(_) => true,
            ChatMember::Administrator(admin) => admin.can_manage_topics == Some(true),
            _ => false,
        };
        if !manages {
            return Err(RemoteError::NotAdmin);
        }
        let count = GetChatMemberCountParams::builder().chat_id(chat.0).build();
        match self.api.get_chat_member_count(&count)?.result {
            2 => Ok(()),
            _ => Err(RemoteError::NotAlone),
        }
    }

    /// The group's name.
    pub fn group_name(&self, chat: ChatId) -> Result<String, RemoteError> {
        let params = GetChatParams::builder().chat_id(chat.0).build();
        Ok(self.api.get_chat(&params)?.result.title.unwrap_or_default())
    }

    pub fn leave(&self, chat: ChatId) -> Result<(), RemoteError> {
        self.api
            .leave_chat(&LeaveChatParams::builder().chat_id(chat.0).build())?;
        Ok(())
    }

    /// The phone commands as Telegram's `/` menu, in `chat` only.
    pub fn set_commands(&self, chat: ChatId) -> Result<(), RemoteError> {
        let commands = crate::MENU
            .iter()
            .map(|(word, about)| {
                BotCommand::builder()
                    .command(*word)
                    .description(*about)
                    .build()
            })
            .collect();
        let params = SetMyCommandsParams::builder()
            .commands(commands)
            .scope(in_group(chat))
            .build();
        self.api.set_my_commands(&params)?;
        Ok(())
    }

    /// `chat`'s `/` menu gone (Unpair).
    pub fn clear_commands(&self, chat: ChatId) -> Result<(), RemoteError> {
        let params = DeleteMyCommandsParams::builder()
            .scope(in_group(chat))
            .build();
        self.api.delete_my_commands(&params)?;
        Ok(())
    }

    /// Drops every update that waited while fuxx wasn't polling.
    pub fn drop_waiting(&self) -> Result<(), RemoteError> {
        self.api.delete_webhook(
            &DeleteWebhookParams::builder()
                .drop_pending_updates(true)
                .build(),
        )?;
        Ok(())
    }

    /// Waits up to `POLL_WAIT` s for updates after `offset`.
    pub fn poll(&self, offset: i64, paired: Option<ChatId>) -> Result<Polled, RemoteError> {
        let kinds = vec![
            AllowedUpdate::Message,
            AllowedUpdate::EditedMessage,
            AllowedUpdate::CallbackQuery,
            AllowedUpdate::MyChatMember,
            AllowedUpdate::ChatMember,
        ];
        let params = GetUpdatesParams::builder()
            .offset(offset)
            .timeout(POLL_WAIT)
            .allowed_updates(kinds)
            .build();
        let updates = self.api.get_updates(&params)?.result;
        let next = updates
            .iter()
            .map(|u| i64::from(u.update_id) + 1)
            .max()
            .unwrap_or(offset);
        let incoming = updates
            .into_iter()
            .filter_map(|u| incoming(u, self.bot_id, paired))
            .collect();
        let now = i64::try_from(fuxx_base::clock::now_unix()).unwrap_or(i64::MAX);
        let clock_offset = self
            .api
            .server_time()
            .and_then(|t| i64::try_from(t).ok())
            .map(|t| t - now);
        Ok(Polled {
            incoming,
            next,
            clock_offset,
        })
    }

    /// Runs one `Out` in `chat`; `sent_of` finds a card's message (for edits).
    pub fn run(
        &self,
        chat: ChatId,
        out: &Out,
        sent_of: impl Fn(CardId) -> Option<Sent>,
    ) -> Result<Done, RemoteError> {
        let c = chat.0;
        match out {
            Out::MakeThread { name, .. } => {
                let params = CreateForumTopicParams::builder()
                    .chat_id(c)
                    .name(name.clone())
                    .build();
                Ok(Done::ThreadMade(ThreadId(
                    self.api
                        .create_forum_topic(&params)?
                        .result
                        .message_thread_id
                        .into(),
                )))
            }
            Out::RenameThread { thread, name } => {
                let params = EditForumTopicParams::builder()
                    .chat_id(c)
                    .message_thread_id(tg(thread.0))
                    .name(name.clone())
                    .build();
                self.api.edit_forum_topic(&params).map(|_| Done::Nothing)
            }
            Out::CloseThread { thread } => {
                let params = CloseForumTopicParams::builder()
                    .chat_id(c)
                    .message_thread_id(tg(thread.0))
                    .build();
                self.api.close_forum_topic(&params).map(|_| Done::Nothing)
            }
            Out::ReopenThread { thread } => {
                let params = ReopenForumTopicParams::builder()
                    .chat_id(c)
                    .message_thread_id(tg(thread.0))
                    .build();
                self.api.reopen_forum_topic(&params).map(|_| Done::Nothing)
            }
            Out::Post {
                to,
                text,
                file,
                buttons,
                card,
            } => {
                let markup = keyboard(buttons);
                let sent = match file {
                    None => Sent {
                        message: self.send_text(c, *to, text, markup)?,
                        file: false,
                        to: *to,
                    },
                    Some((name, body)) => Sent {
                        message: self.send_file(c, *to, text, name, body, markup)?,
                        file: true,
                        to: *to,
                    },
                };
                Ok(Done::Posted(*card, sent))
            }
            Out::EditCard {
                card,
                text,
                buttons,
            } => match sent_of(*card) {
                Some(sent) => self
                    .edit(c, sent, text, keyboard(buttons))
                    .map(|()| Done::Nothing),
                None => Ok(Done::Nothing),
            },
            Out::Ack { tap, text } => {
                let params = AnswerCallbackQueryParams::builder()
                    .callback_query_id(tap.clone())
                    .maybe_text(text.clone())
                    .build();
                self.api
                    .answer_callback_query(&params)
                    .map(|_| Done::Nothing)
            }
            Out::Leave { chat } => self.leave(*chat).map(|()| Done::Nothing),
            Out::Typing { thread } => {
                let params = SendChatActionParams::builder()
                    .chat_id(c)
                    .message_thread_id(tg(thread.0))
                    .action(ChatAction::Typing)
                    .build();
                self.api.send_chat_action(&params).map(|_| Done::Nothing)
            }
        }
    }

    fn send_text(
        &self,
        chat: i64,
        to: Place,
        text: &str,
        markup: Option<InlineKeyboardMarkup>,
    ) -> Result<MessageId, RemoteError> {
        let sent = formatted(text, TEXT_MAX, |text, mode| {
            let params = SendMessageParams::builder()
                .chat_id(chat)
                .maybe_message_thread_id(thread(to))
                .text(text)
                .maybe_parse_mode(mode)
                .maybe_reply_markup(markup.clone().map(ReplyMarkup::InlineKeyboardMarkup))
                .build();
            self.api.send_message(&params)
        })?;
        Ok(MessageId(sent.result.message_id.into()))
    }

    /// A card's text (a file's caption) and buttons, changed.
    fn edit(
        &self,
        chat: i64,
        sent: Sent,
        text: &str,
        markup: Option<InlineKeyboardMarkup>,
    ) -> Result<(), RemoteError> {
        if sent.file {
            formatted(text, CAPTION_MAX, |text, mode| {
                let params = EditMessageCaptionParams::builder()
                    .chat_id(chat)
                    .message_id(tg(sent.message.0))
                    .caption(text)
                    .maybe_parse_mode(mode)
                    .maybe_reply_markup(markup.clone())
                    .build();
                self.api.edit_message_caption(&params)
            })?;
        } else {
            formatted(text, TEXT_MAX, |text, mode| {
                let params = EditMessageTextParams::builder()
                    .chat_id(chat)
                    .message_id(tg(sent.message.0))
                    .text(text)
                    .maybe_parse_mode(mode)
                    .maybe_reply_markup(markup.clone())
                    .build();
                self.api.edit_message_text(&params)
            })?;
        }
        Ok(())
    }

    /// Sends `body` as a document named `name`, with `text` as its caption.
    fn send_file(
        &self,
        chat: i64,
        to: Place,
        text: &str,
        name: &str,
        body: &str,
        markup: Option<InlineKeyboardMarkup>,
    ) -> Result<MessageId, RemoteError> {
        let n = self.posts.fetch_add(1, Ordering::Relaxed);
        let folder = self
            .scratch
            .join(format!("post-{}-{n}", std::process::id()));
        let path = folder.join(file_name(name));
        write_private(&folder, &path, body).map_err(|e| RemoteError::Api {
            code: 0,
            about: e.to_string(),
        })?;
        let sent = formatted(text, CAPTION_MAX, |text, mode| {
            let params = SendDocumentParams::builder()
                .chat_id(chat)
                .maybe_message_thread_id(thread(to))
                .document(InputFile { path: path.clone() })
                .caption(text)
                .maybe_parse_mode(mode)
                .maybe_reply_markup(markup.clone().map(ReplyMarkup::InlineKeyboardMarkup))
                .build();
            self.api.send_document(&params)
        });
        let _ = std::fs::remove_dir_all(&folder);
        Ok(MessageId(sent?.result.message_id.into()))
    }
}

/// A Telegram id: the core's ids are 64-bit for Discord; Telegram's own are 32-bit, and only Telegram's reach here.
fn tg(id: i64) -> i32 {
    id as i32
}

fn thread(place: Place) -> Option<i32> {
    match place {
        Place::Thread(thread) => Some(tg(thread.0)),
        Place::Main => None,
    }
}

/// Sends `md` formatted (Telegram HTML, fitted to `max`); when Telegram refuses the formatting, once more as plain
/// text.
fn formatted<T>(
    md: &str,
    max: usize,
    send: impl Fn(String, Option<ParseMode>) -> Result<T, RemoteError>,
) -> Result<T, RemoteError> {
    match send(html(md, max), Some(ParseMode::Html)) {
        Err(e) if refused_formatting(&e) => send(plain_text(md, max), None),
        sent => sent,
    }
}

/// A file name of letters, digits, `.`, `-` and `_` only.
fn file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || ".-_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe.trim_matches('.').is_empty() {
        "file.md".into()
    } else {
        safe
    }
}

/// `body` written to `path` in a new folder only you can read.
fn write_private(folder: &Path, path: &Path, body: &str) -> std::io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    std::io::Write::write_all(&mut file, body.as_bytes())
}

/// A menu scope of the one group.
fn in_group(chat: ChatId) -> BotCommandScope {
    BotCommandScope::Chat(BotCommandScopeChat::builder().chat_id(chat.0).build())
}

#[cfg(test)]
#[path = "bot_tests.rs"]
mod tests;
