//! Settings → Remote's setup guide: making the bot and the group, step by step, as a sheet.

use gpui::{App, PromptLevel, Window};

const TITLE: &str = "Set up Flying fuxx";
const GUIDE: &str = "1. In Telegram, open @BotFather, send /newbot and follow it. Copy the token it gives you.\n\
2. Make a new group with only you in it. In its settings, turn Topics on.\n\
3. Add your bot to the group and make it an admin with Manage topics.\n\
4. Here, choose Paste token, then Pair, and send the code fuxx shows in the group.\n\
5. In any agent tab, type /flying-fuxx: that tab gets its own topic. Type /flying-fuxx again (or /land on the \
phone) to turn it off.\n\n\
Your phone gets each turn's final answer and the agent's questions; you can type to the agent there, and use \
/status, /tasks, /subagents, /model and /mode. While a tab is remote, fuxx keeps the Mac from idle-sleeping (closing \
the lid still sleeps it). The token stays in your Keychain, and nothing goes through a fuxx server.";

pub(super) fn show(window: &mut Window, cx: &mut App) {
    let _answer = window.prompt(PromptLevel::Info, TITLE, Some(GUIDE), &["OK"], cx);
}
