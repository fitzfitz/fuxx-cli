//! Settings → Remote's setup guide, as a sheet: for Telegram, making the bot and the group; for Discord (M11bi), the
//! bot and your own server, step by step.

use fuxx_remote::ChatKind;
use gpui::{App, PromptLevel, Window};

const TITLE: &str = "Set up Flying fuxx";
pub(super) const GUIDE: &str = "1. In Telegram, open @BotFather, send /newbot and follow its steps. Copy the token it gives you.\n\
2. In Telegram, make a new group with your bot as the only other member.\n\
3. In the group's settings, turn Topics on.\n\
4. In the group's members, make your bot an admin with Manage topics.\n\
5. Here in fuxx, choose Paste token. Settings shows your bot's name.\n\
6. Choose Pair. fuxx shows a code like FLY-1234.\n\
7. In Telegram, open the group's General topic and send that code as a message. Settings switches to Paired, and \
the bot says so in the group.\n\
8. In any agent tab, type /flying-fuxx: that tab gets its own topic. Type /flying-fuxx again (or /land on the \
phone) to turn it off.\n\n\
Your phone gets each turn's final answer and the agent's questions; you can type to the agent there. In a topic, \
type / to see the commands: /status, /tasks, /subagents, /model, /mode, /clear, /compact, /land and /list. While a \
tab is remote, fuxx keeps the Mac from idle-sleeping (closing the lid still sleeps it). The token stays in your \
Keychain, and nothing goes through a fuxx server.";

pub(super) const GUIDE_DISCORD: &str = "1. In the Discord Developer Portal, make a new application, open Bot, copy its token, \
turn Public Bot off, and turn on Message Content Intent and Server Members Intent.\n\
2. In Discord, make a new server with only you in it, and a text channel for fuxx.\n\
3. In the Portal's OAuth2 URL generator, pick bot and applications.commands, the permissions View Channel, Send \
Messages, Send Messages in Threads, Create Public Threads, Manage Threads, Read Message History and Attach Files, \
open the link and add the bot to that server.\n\
4. Here in fuxx, choose Discord, then Paste token. Settings shows your bot's name.\n\
5. Choose Pair. fuxx shows a code like FLY-1234.\n\
6. Send that code as a message in the channel. Settings switches to Paired, and the bot says so there.\n\
7. Set the server's notifications to All messages, so each thread tells your phone.\n\
8. In any agent tab, type /flying-fuxx: that tab gets its own thread. Type /flying-fuxx again (or /land on the \
phone) to turn it off.\n\n\
Your phone gets each turn's final answer and the agent's questions; you can type to the agent there. In a thread, \
type / to see the commands: /status, /tasks, /subagents, /model, /mode, /clear, /compact, /land and /list. While a \
tab is remote, fuxx keeps the Mac from idle-sleeping (closing the lid still sleeps it). The token stays in your \
Keychain, and nothing goes through a fuxx server.";

pub(super) fn show(app: ChatKind, window: &mut Window, cx: &mut App) {
    let guide = match app {
        ChatKind::Telegram => GUIDE,
        ChatKind::Discord => GUIDE_DISCORD,
    };
    let _answer = window.prompt(PromptLevel::Info, TITLE, Some(guide), &["OK"], cx);
}
