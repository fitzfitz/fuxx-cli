//! The Telegram bot as the host's `ChatApp`: each call is the bot's own; Telegram needs no pairing pushed to it (its
//! updates are filtered by the paired chat on each poll).

use crate::telegram::bot::{Bot, Clocked};
use crate::{CardId, ChatApp, ChatId, ChatKind, Done, Out, Pairing, Polled, RemoteError, Sent};
use frankenstein::TelegramApi;

impl<A> ChatApp for Bot<A>
where
    A: TelegramApi<Error = RemoteError> + Clocked + Send + Sync,
{
    fn kind(&self) -> ChatKind {
        ChatKind::Telegram
    }

    fn me(&self) -> Result<(u64, String), RemoteError> {
        Bot::me(self)
    }

    fn set_pairing(&self, _pairing: Option<Pairing>) -> Result<(), RemoteError> {
        Ok(())
    }

    fn check_place(&self, chat: ChatId) -> Result<(), RemoteError> {
        self.check_group(chat)
    }

    fn place_name(&self, chat: ChatId) -> Result<String, RemoteError> {
        self.group_name(chat)
    }

    fn leave(&self, chat: ChatId) -> Result<(), RemoteError> {
        Bot::leave(self, chat)
    }

    fn set_commands(&self, chat: ChatId) -> Result<(), RemoteError> {
        Bot::set_commands(self, chat)
    }

    fn clear_commands(&self, chat: ChatId) -> Result<(), RemoteError> {
        Bot::clear_commands(self, chat)
    }

    fn drop_waiting(&self) -> Result<(), RemoteError> {
        Bot::drop_waiting(self)
    }

    fn poll(&self, cursor: i64, paired: Option<ChatId>) -> Result<Polled, RemoteError> {
        Bot::poll(self, cursor, paired)
    }

    fn run(
        &self,
        chat: ChatId,
        out: &Out,
        sent_of: &dyn Fn(CardId) -> Option<Sent>,
    ) -> Result<Done, RemoteError> {
        Bot::run(self, chat, out, sent_of)
    }
}
