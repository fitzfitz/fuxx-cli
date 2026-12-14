//! Settings → Remote's setup guide: making the bot and the group, step by step, as a sheet.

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

pub(super) fn show(window: &mut Window, cx: &mut App) {
    let _answer = window.prompt(PromptLevel::Info, TITLE, Some(GUIDE), &["OK"], cx);
}
