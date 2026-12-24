//! The UI thread's side of Flying fuxx: loading at launch (the Keychain's token, the pairing — the group checked
//! again, since someone may have joined while fuxx was off — and closing the topics a crash left open), Settings'
//! actions (paste the token, unpair, forget the token), the threads' events (updates for the core; topics made or not;
//! posts that hit a closed or deleted topic; failures that stop it, as does someone joining the group) and quitting
//! (every remote tab lands, its topic closed, within 3 s); the group's `/` menu set while paired and cleared on Unpair.
//! Pairing itself is `pairing`.

use super::{Flying, files, link, pairing, tabs};
use fuxx_remote::{
    Bot, ChatApp, ChatId, ChatKind, CurlApi, CurlRest, DiscordBot, Incoming, Kind, Out, Pairing,
    Place, Remote, RemoteError, ThreadId, Token, keychain,
};
use gpui::App;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long quitting waits for the topics to close.
const QUIT_WAIT: Duration = Duration::from_secs(3);

/// Where Flying fuxx stands, as Settings shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PairingState {
    NoToken,
    Unpaired {
        bot: String,
    },
    Pairing {
        bot: String,
        code: fuxx_remote::PairCode,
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

pub(super) fn trouble(bot: &str, e: &RemoteError, kind: ChatKind) -> PairingState {
    PairingState::Trouble {
        bot: bot.into(),
        why: e.words(kind),
    }
}

/// Now on Telegram's clock: the Mac's, moved by how far Telegram's is ahead.
pub(super) fn telegram_now(local: u64, offset: i64) -> u64 {
    local.saturating_add_signed(offset)
}

pub(super) fn now(cx: &App) -> u64 {
    telegram_now(
        fuxx_base::clock::now_unix(),
        cx.global::<Flying>().clock_offset,
    )
}

/// Whether an event from link generation `of` is from the link running now (`current`).
pub(super) fn fresh(of: u64, current: u64) -> bool {
    of == current
}

/// What stops remote for good when `msg` arrives: someone joining the paired group.
pub(super) fn stops_remote(msg: &Incoming, paired: ChatId) -> Option<RemoteError> {
    (msg.kind == Kind::Joined && msg.chat == paired).then_some(RemoteError::NotAlone)
}

/// The bot for `token`'s app (`outgoing`: fuxx's folder for files on their way out).
fn new_bot(token: Token, outgoing: PathBuf) -> Result<Arc<dyn ChatApp>, RemoteError> {
    match token.kind() {
        ChatKind::Telegram => {
            let id = token.bot_id();
            Ok(Arc::new(Bot::new(CurlApi::new(token), id, outgoing)))
        }
        ChatKind::Discord => Ok(Arc::new(DiscordBot::new(
            CurlRest::new(token.clone()),
            token,
            outgoing,
        ))),
    }
}

/// The phone commands as `chat`'s `/` menu (`on`), or that menu gone, off the UI thread. A convenience: a failure is
/// only logged.
pub(super) fn menu(cx: &mut App, chat: ChatId, on: bool) {
    let Some(bot) = cx.global::<Flying>().bot.clone() else {
        return;
    };
    cx.background_executor()
        .spawn(async move {
            let done = if on {
                bot.set_commands(chat)
            } else {
                bot.clear_commands(chat)
            };
            if let Err(e) = done {
                eprintln!("[fuxx] flying fuxx: the / menu: {e}");
            }
        })
        .detach();
}

/// The core for `pairing`, with a random mark for this run's cards.
pub(super) fn new_remote(pairing: Pairing) -> Remote {
    let run = fuxx_base::os::random_bytes::<2>().map_or(0, u16::from_be_bytes);
    Remote::new(pairing, run)
}

/// Starts a new link (the old one, if any, stops and is never heard again).
pub(super) fn start_link(cx: &mut App, bot: Arc<dyn ChatApp>, paired: Option<ChatId>) {
    let f = cx.global_mut::<Flying>();
    f.link_gen += 1;
    f.link = Some(link::start(bot, paired, f.events.clone(), f.link_gen));
}

/// What launch reads off the UI thread.
struct Loaded {
    bot: Arc<dyn ChatApp>,
    name: String,
    pairing: Option<(Pairing, String)>,
    topics: Option<(ChatId, Vec<ThreadId>)>,
    checked: Option<Result<(), RemoteError>>,
}

/// At launch, off the UI thread: the token, the bot's name, the pairing (its group checked again) and the topics
/// left open.
pub(super) fn load(cx: &mut App) {
    let (dir, app) = (
        cx.global::<Flying>().dir.clone(),
        cx.global::<Flying>().kind(),
    );
    let task = cx.background_executor().spawn(async move {
        let token = keychain::load(app)?;
        let bot = new_bot(token, files::outgoing(&dir)).ok()?;
        let name = bot
            .me()
            .map_or_else(|_| "your bot".to_string(), |(_, name)| name);
        // A pairing made with the other app isn't this one's.
        let pairing = files::load_pairing(&dir).filter(|(p, _)| p.app == app);
        let checked = pairing.as_ref().map(|(p, _)| bot.check_place(p.chat));
        let topics = files::load_topics(&dir);
        Some(Loaded {
            bot,
            name,
            pairing,
            topics,
            checked,
        })
    });
    cx.spawn(async move |cx| {
        if let Some(loaded) = task.await {
            cx.update(|cx| self::loaded(loaded, cx));
        }
    })
    .detach();
}

fn loaded(l: Loaded, cx: &mut App) {
    let bot = l.bot;
    cx.global_mut::<Flying>().bot = Some(bot.clone());
    let Some((pairing, group)) = l.pairing else {
        cx.global_mut::<Flying>().state = PairingState::Unpaired { bot: l.name };
        return;
    };
    // The group changed while fuxx was off (someone joined, the bot lost its rights): say so, don't reach it.
    // Offline: it can't be checked now; the threads will find out.
    if let Some(Err(e)) = l.checked.filter(|c| c.as_ref().is_err_and(stops_at_launch)) {
        let f = cx.global_mut::<Flying>();
        if forgets_pairing(&e) {
            files::forget_pairing(&f.dir);
        }
        f.state = trouble(&l.name, &e, bot.kind());
        return;
    }
    let _ = bot.set_pairing(Some(pairing));
    start_link(cx, bot, Some(pairing.chat));
    menu(cx, pairing.chat, true);
    let f = cx.global_mut::<Flying>();
    if let (Some((chat, open)), Some(link)) = (l.topics, &f.link)
        && chat == pairing.chat
    {
        link.send(
            chat,
            open.into_iter()
                .map(|thread| Out::CloseThread { thread })
                .collect(),
        );
    }
    f.remote = Some(new_remote(pairing));
    f.state = PairingState::Paired { bot: l.name, group };
}

/// A failure after which the pairing is no good: the group has someone else in it, or the bot is out of it.
/// Whether the launch check's `e` keeps remote off. Not when offline (the threads find out), nor for a server the
/// bot was added to while fuxx was off (the Gateway lists it, and it is left as it would be live).
pub(super) fn stops_at_launch(e: &RemoteError) -> bool {
    !matches!(e, RemoteError::Offline | RemoteError::OtherServers(_))
}

fn forgets_pairing(e: &RemoteError) -> bool {
    matches!(
        e,
        RemoteError::NotAlone | RemoteError::Kicked | RemoteError::Moved(_)
    )
}

/// Settings' Paste token: the clipboard's token, checked with Telegram, then kept in the Keychain.
pub(crate) fn paste_token(cx: &mut App) {
    let pasted = cx.read_from_clipboard().and_then(|item| item.text());
    let kind = cx.global::<Flying>().kind();
    let Some(token) = pasted.and_then(|text| Token::parse(kind, &text).ok()) else {
        cx.global_mut::<Flying>().note = Some(super::app_choice::not_a_token(kind).into());
        return;
    };
    let dir = cx.global::<Flying>().dir.clone();
    cx.global_mut::<Flying>().busy = true;
    let task = cx.background_executor().spawn(async move {
        let bot = new_bot(token.clone(), files::outgoing(&dir))?;
        let (_, name) = bot.me()?;
        keychain::save(&token)?;
        Ok::<_, RemoteError>((bot, name))
    });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            let f = cx.global_mut::<Flying>();
            f.busy = false;
            match result {
                Ok((bot, name)) => {
                    (f.bot, f.note) = (Some(bot), None);
                    f.state = PairingState::Unpaired { bot: name };
                }
                Err(e) => f.note = Some(e.words(kind)),
            }
        });
    })
    .detach();
}

/// Settings' Unpair: every remote tab lands, and fuxx forgets the group.
pub(crate) fn unpair(cx: &mut App) {
    let chat = cx
        .global::<Flying>()
        .remote
        .as_ref()
        .map(|r| r.pairing().chat);
    if let Some(chat) = chat {
        menu(cx, chat, false);
    }
    if let Some(bot) = &cx.global::<Flying>().bot {
        let _ = bot.set_pairing(None);
    }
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
    let kind = cx.global::<Flying>().kind();
    unpair(cx);
    let f = cx.global_mut::<Flying>();
    (f.bot, f.state, f.note) = (None, PairingState::NoToken, None);
    cx.background_executor()
        .spawn(async move { keychain::forget(kind) })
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
        remote.open_threads(),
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

/// The once-a-second tick: the typing signs due now go out (when paired). Unlike `with_remote`, nothing else
/// changes, so the topics file isn't written every second.
pub(super) fn typing_tick(cx: &mut App, now_ms: u64) {
    if !cx.has_global::<Flying>() {
        return;
    }
    let f = cx.global_mut::<Flying>();
    let Some(remote) = f.remote.as_mut() else {
        return;
    };
    let outs = remote.typing(now_ms);
    let chat = remote.pairing().chat;
    if let (false, Some(link)) = (outs.is_empty(), &f.link) {
        link.send(chat, outs);
    }
}

/// An event from link generation `of`; one from a link since replaced is dropped.
pub(super) fn on_event(of: u64, event: link::Event, cx: &mut App) {
    if !fresh(of, cx.global::<Flying>().link_gen) {
        return;
    }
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
        link::Event::ThreadMade { tab, thread } => {
            with_remote(cx, |remote, _| (remote.thread_made(tab, thread), ()));
        }
        link::Event::TopicFailed { tab } => {
            with_remote(cx, |remote, _| (remote.thread_failed(tab), ()));
            let app = cx.global::<Flying>().kind();
            tabs::land_one(tab, super::app_choice::no_thread(app), cx);
        }
        link::Event::PostFailed { out, why } => {
            with_remote(cx, |remote, _| (remote.post_failed(out, why), ()));
        }
        link::Event::Fatal(e) => stopped(&e, cx),
    }
}

fn arrived(msg: Incoming, gap: bool, cx: &mut App) {
    let now = now(cx);
    if let PairingState::Pairing { code, .. } = cx.global::<Flying>().state.clone() {
        pairing::arrived(&code, msg, now, cx);
        return;
    }
    let paired = cx
        .global::<Flying>()
        .remote
        .as_ref()
        .map(|r| r.pairing().chat);
    let stops = paired.and_then(|chat| stops_remote(&msg, chat));
    let step = with_remote(cx, |remote, cx| {
        let step = remote.incoming(msg, now, gap, &tabs::Look::new(cx, &remote.remote_tabs()));
        (step.out, step.to_tab)
    });
    if let Some(to_tab) = step {
        tabs::run(to_tab, cx);
    }
    if let Some(e) = stops {
        stopped(&e, cx);
    }
}

/// A failure that stops Flying fuxx (or someone joining the group): every tab lands, and Settings says why. The
/// topics' last posts (if any) still go: the link's sender finishes its queue.
pub(super) fn stopped(e: &RemoteError, cx: &mut App) {
    if let Some(remote) = cx.global_mut::<Flying>().remote.as_mut() {
        remote.trouble();
    }
    tabs::land_all(cx);
    let f = cx.global_mut::<Flying>();
    (f.remote, f.link) = (None, None);
    if forgets_pairing(e) {
        files::forget_pairing(&f.dir);
    }
    f.state = trouble(f.state.bot(), e, f.kind());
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

/// fuxx's own words in General, shown exactly as written.
pub(super) fn post(text: &str) -> Out {
    Out::Post {
        to: Place::Main,
        text: fuxx_remote::plain(text),
        file: None,
        buttons: Vec::new(),
        card: None,
    }
}
