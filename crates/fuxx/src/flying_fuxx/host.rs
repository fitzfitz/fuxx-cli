//! The UI thread's side of Flying fuxx: loading at launch (the Keychain's token, the pairing; closing the topics a
//! crash left open), Settings' actions (paste the token, pair, cancel, unpair, forget the token), pairing itself (the
//! code, then the group checked: Topics on, the bot an admin with Manage topics, nobody else in it), the threads'
//! events (updates for the core, topics made, posts that hit a closed or deleted topic, failures that stop it) and
//! quitting (every remote tab lands, its topic closed, within 3 s).

use super::{Flying, files, link, tabs};
use fuxx_remote::{
    Bot, ChatId, CurlApi, Incoming, Out, PairCode, Pairing, Place, Remote, RemoteError, Token,
    TopicId, keychain, try_pair,
};
use gpui::App;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long quitting waits for the topics to close.
const QUIT_WAIT: Duration = Duration::from_secs(3);
const PAIRED: &str = "fuxx is paired with this group. At the Mac, type /flying-fuxx in an agent tab to reach it from here.";
const NOT_A_TOKEN: &str =
    "The clipboard doesn't hold a bot token. Copy the one @BotFather gave you, then try again.";

/// Where Flying fuxx stands, as Settings shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PairingState {
    NoToken,
    Unpaired {
        bot: String,
    },
    Pairing {
        bot: String,
        code: PairCode,
        problem: Option<String>,
    },
    Paired {
        bot: String,
        group: String,
    },
    Trouble {
        bot: String,
        why: String,
    },
}

impl PairingState {
    pub(crate) fn bot(&self) -> &str {
        match self {
            PairingState::NoToken => "",
            PairingState::Unpaired { bot }
            | PairingState::Pairing { bot, .. }
            | PairingState::Paired { bot, .. }
            | PairingState::Trouble { bot, .. } => bot,
        }
    }
}

/// What a message means while pairing.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum PairStep {
    Ignore,
    Refused(String),
    Check(Pairing),
}

pub(super) fn pair_step(code: &PairCode, msg: &Incoming, now: u64) -> PairStep {
    match try_pair(code, msg, now) {
        None => PairStep::Ignore,
        Some(Err(e)) => PairStep::Refused(e.to_string()),
        Some(Ok(pairing)) => PairStep::Check(pairing),
    }
}

/// Pairing refused for `e`: the code stays up, with why.
pub(super) fn refused(bot: &str, code: PairCode, e: &RemoteError) -> PairingState {
    PairingState::Pairing {
        bot: bot.into(),
        code,
        problem: Some(e.to_string()),
    }
}

pub(super) fn trouble(bot: &str, e: &RemoteError) -> PairingState {
    PairingState::Trouble {
        bot: bot.into(),
        why: e.to_string(),
    }
}

/// Now on Telegram's clock: the Mac's, moved by how far Telegram's is ahead.
pub(super) fn telegram_now(local: u64, offset: i64) -> u64 {
    local.saturating_add_signed(offset)
}

fn now(cx: &App) -> u64 {
    telegram_now(
        fuxx_base::clock::now_unix(),
        cx.global::<Flying>().clock_offset,
    )
}

fn new_bot(token: Token, cx: &App) -> Arc<Bot<CurlApi>> {
    let id = token.bot_id();
    Arc::new(Bot::new(
        CurlApi::new(token),
        id,
        files::outgoing(&cx.global::<Flying>().dir),
    ))
}

/// At launch, off the UI thread: the token, the bot's name, the pairing and the topics left open.
pub(super) fn load(cx: &mut App) {
    let dir = cx.global::<Flying>().dir.clone();
    let task = cx.background_executor().spawn(async move {
        let token = keychain::load()?;
        let name = Bot::new(
            CurlApi::new(token.clone()),
            token.bot_id(),
            files::outgoing(&dir),
        )
        .me()
        .map_or_else(|_| "your bot".to_string(), |(_, name)| name);
        Some((
            token,
            name,
            files::load_pairing(&dir),
            files::load_topics(&dir),
        ))
    });
    cx.spawn(async move |cx| {
        if let Some((token, name, pairing, topics)) = task.await {
            cx.update(|cx| loaded(token, name, pairing, topics, cx));
        }
    })
    .detach();
}

fn loaded(
    token: Token,
    name: String,
    pairing: Option<(Pairing, String)>,
    topics: Option<(ChatId, Vec<TopicId>)>,
    cx: &mut App,
) {
    let bot = new_bot(token, cx);
    let f = cx.global_mut::<Flying>();
    f.bot = Some(bot.clone());
    let Some((pairing, group)) = pairing else {
        f.state = PairingState::Unpaired { bot: name };
        return;
    };
    let link = link::start(bot, Some(pairing.chat), f.events.clone());
    if let Some((chat, open)) = topics.filter(|(chat, _)| *chat == pairing.chat) {
        link.send(
            chat,
            open.into_iter()
                .map(|topic| Out::CloseTopic { topic })
                .collect(),
        );
    }
    f.link = Some(link);
    f.remote = Some(Remote::new(pairing));
    f.state = PairingState::Paired { bot: name, group };
    let _ = files::save_topics(&f.dir, pairing.chat, &[]);
}

/// Settings' Paste token: the clipboard's token, checked with Telegram, then kept in the Keychain.
pub(crate) fn paste_token(cx: &mut App) {
    let pasted = cx.read_from_clipboard().and_then(|item| item.text());
    let Some(token) = pasted.and_then(|text| Token::parse(&text).ok()) else {
        cx.global_mut::<Flying>().note = Some(NOT_A_TOKEN.into());
        return;
    };
    let dir = cx.global::<Flying>().dir.clone();
    cx.global_mut::<Flying>().busy = true;
    let checked = token.clone();
    let task = cx.background_executor().spawn(async move {
        let (_, name) = Bot::new(
            CurlApi::new(checked.clone()),
            checked.bot_id(),
            files::outgoing(&dir),
        )
        .me()?;
        keychain::save(&checked)?;
        Ok::<_, RemoteError>(name)
    });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            let bot = result.is_ok().then(|| new_bot(token, cx));
            let f = cx.global_mut::<Flying>();
            f.busy = false;
            match result {
                Ok(name) => {
                    (f.bot, f.note) = (bot, None);
                    f.state = PairingState::Unpaired { bot: name };
                }
                Err(e) => f.note = Some(e.to_string()),
            }
        });
    })
    .detach();
}

/// Settings' Pair (or Pair again): a new code, and polling for it.
pub(crate) fn pair(cx: &mut App) {
    let now = now(cx);
    let f = cx.global_mut::<Flying>();
    let Some(bot) = f.bot.clone() else { return };
    let code = PairCode::new(fuxx_base::os::random_bytes::<2>().unwrap_or_default(), now);
    f.state = PairingState::Pairing {
        bot: f.state.bot().into(),
        code,
        problem: None,
    };
    match &f.link {
        Some(link) => link.set_paired(None),
        None => f.link = Some(link::start(bot, None, f.events.clone())),
    }
}

/// Settings' Cancel while pairing.
pub(crate) fn cancel_pairing(cx: &mut App) {
    let f = cx.global_mut::<Flying>();
    f.link = None;
    f.state = PairingState::Unpaired {
        bot: f.state.bot().into(),
    };
}

/// Settings' Unpair: every remote tab lands, and fuxx forgets the group.
pub(crate) fn unpair(cx: &mut App) {
    with_remote(cx, |remote, _| {
        let tabs = remote.remote_tabs();
        (
            tabs.iter().flat_map(|tab| remote.tab_off(*tab)).collect(),
            (),
        )
    });
    tabs::land_all(cx);
    let f = cx.global_mut::<Flying>();
    f.remote = None;
    f.link = None;
    files::forget_pairing(&f.dir);
    f.state = PairingState::Unpaired {
        bot: f.state.bot().into(),
    };
    super::hold_awake(cx, false);
}

/// Settings' Forget token: unpaired, and the token out of the Keychain.
pub(crate) fn forget_token(cx: &mut App) {
    unpair(cx);
    let f = cx.global_mut::<Flying>();
    (f.bot, f.state, f.note) = (None, PairingState::NoToken, None);
    cx.background_executor()
        .spawn(async move { keychain::forget() })
        .detach();
}

/// Runs `change` on the core (when paired), sends what it gives, and keeps the open-topics file and the Mac's
/// wakefulness in step with it. `None` when not paired.
pub(crate) fn with_remote<R>(
    cx: &mut App,
    change: impl FnOnce(&mut Remote, &App) -> (Vec<Out>, R),
) -> Option<R> {
    if !cx.has_global::<Flying>() {
        return None;
    }
    let mut remote = cx.global_mut::<Flying>().remote.take()?;
    let (outs, result) = change(&mut remote, cx);
    let (chat, open, any) = (
        remote.pairing().chat,
        remote.open_topics(),
        !remote.remote_tabs().is_empty(),
    );
    let f = cx.global_mut::<Flying>();
    f.remote = Some(remote);
    if let Some(link) = &f.link {
        link.send(chat, outs);
    }
    let _ = files::save_topics(&f.dir, chat, &open);
    super::hold_awake(cx, any);
    Some(result)
}

/// An event from the threads.
pub(super) fn on_event(event: link::Event, cx: &mut App) {
    match event {
        link::Event::Polled {
            incoming,
            gap,
            clock_offset,
        } => {
            if let Some(offset) = clock_offset {
                cx.global_mut::<Flying>().clock_offset = offset;
            }
            for msg in incoming {
                arrived(msg, gap, cx);
            }
        }
        link::Event::TopicMade { tab, topic } => {
            with_remote(cx, |remote, _| (remote.topic_made(tab, topic), ()));
        }
        link::Event::PostFailed { out, why } => {
            with_remote(cx, |remote, _| (remote.post_failed(out, why), ()));
        }
        link::Event::Fatal(e) => stopped(&e, cx),
    }
}

fn arrived(msg: Incoming, gap: bool, cx: &mut App) {
    let now = now(cx);
    let state = cx.global::<Flying>().state.clone();
    if let PairingState::Pairing { code, .. } = state {
        match pair_step(&code, &msg, now) {
            PairStep::Ignore => {}
            PairStep::Refused(why) => {
                let bot = cx.global::<Flying>().state.bot().to_string();
                refuse(
                    msg.chat,
                    PairingState::Pairing {
                        bot,
                        code,
                        problem: Some(why),
                    },
                    cx,
                );
            }
            PairStep::Check(pairing) => check(pairing, code, cx),
        }
        return;
    }
    let step = with_remote(cx, |remote, cx| {
        let step = remote.incoming(msg, now, gap, &tabs::Look::new(cx, &remote.remote_tabs()));
        (step.out, step.to_tab)
    });
    if let Some(to_tab) = step {
        tabs::run(to_tab, cx);
    }
}

/// The code came from a group that can't pair: `state` says why, in Settings, and the group hears it too.
fn refuse(chat: ChatId, state: PairingState, cx: &mut App) {
    let PairingState::Pairing {
        problem: Some(why), ..
    } = &state
    else {
        return;
    };
    let tell = post(why);
    let f = cx.global_mut::<Flying>();
    f.state = state;
    if let Some(link) = &f.link {
        link.send(chat, vec![tell]);
    }
}

/// The code came from `pairing`'s group: its bot rights and members checked off the UI thread.
fn check(pairing: Pairing, code: PairCode, cx: &mut App) {
    let Some(bot) = cx.global::<Flying>().bot.clone() else {
        return;
    };
    cx.global_mut::<Flying>().busy = true;
    let task = cx.background_executor().spawn(async move {
        bot.check_group(pairing.chat)?;
        bot.group_name(pairing.chat)
    });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            cx.global_mut::<Flying>().busy = false;
            match result {
                Ok(group) => paired(pairing, group, cx),
                Err(e) => {
                    let bot = cx.global::<Flying>().state.bot().to_string();
                    refuse(pairing.chat, refused(&bot, code, &e), cx);
                }
            }
        });
    })
    .detach();
}

fn paired(pairing: Pairing, group: String, cx: &mut App) {
    let f = cx.global_mut::<Flying>();
    let _ = files::save_pairing(&f.dir, &pairing, &group);
    f.remote = Some(Remote::new(pairing));
    f.state = PairingState::Paired {
        bot: f.state.bot().into(),
        group,
    };
    if let Some(link) = &f.link {
        link.set_paired(Some(pairing.chat));
        link.send(pairing.chat, vec![post(PAIRED)]);
    }
}

/// A failure that stops Flying fuxx: every tab lands (nothing posted; it would fail), and Settings says why.
fn stopped(e: &RemoteError, cx: &mut App) {
    if let Some(remote) = cx.global_mut::<Flying>().remote.as_mut() {
        remote.trouble();
    }
    tabs::land_all(cx);
    let f = cx.global_mut::<Flying>();
    (f.remote, f.link) = (None, None);
    if matches!(e, RemoteError::Moved(_) | RemoteError::Kicked) {
        files::forget_pairing(&f.dir);
    }
    f.state = trouble(f.state.bot(), e);
    super::hold_awake(cx, false);
}

/// fuxx is quitting: each remote tab's topic says so and closes, waiting at most `QUIT_WAIT`; what didn't close is
/// kept for the next launch to close.
pub(super) fn quit(cx: &mut App) {
    super::hold_awake(cx, false);
    let f = cx.global_mut::<Flying>();
    f.link = None;
    let (Some(remote), Some(bot)) = (f.remote.as_mut(), f.bot.clone()) else {
        return;
    };
    let chat = remote.pairing().chat;
    let left = link::run_before(&bot, chat, remote.quit(), Instant::now() + QUIT_WAIT);
    let _ = files::save_topics(&f.dir, chat, &left);
}

fn post(text: &str) -> Out {
    Out::Post {
        to: Place::General,
        text: text.into(),
        file: None,
        buttons: Vec::new(),
        card: None,
    }
}
