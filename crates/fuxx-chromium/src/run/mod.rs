//! `run`: a Chrome on a pipe (`chrome`), fuxx on this program's stdin (one end of a socket pair), others by the `door`,
//! and between them the `mux`. Everything meets in one loop here. When fuxx goes, Chrome is asked to close, so it keeps
//! what it should; when Chrome goes, so does the helper. Must not: open a port before the door is asked for.

mod chrome;
mod door;
mod mux;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, SyncSender};

use serde_json::json;

use chrome::Chrome;
use door::Door;
use mux::{ClientId, Mux, Out};

/// fuxx itself; the door's clients count from 1.
const FUXX: ClientId = ClientId(0);

/// How far behind a client may fall, in messages, before it is let go: a stuck one must not fill the memory.
const BEHIND: usize = 4096;

pub(crate) struct Options {
    chrome: PathBuf,
    profile: PathBuf,
    /// How many pixels a point has on the screen fuxx is on.
    scale: f64,
}

impl Options {
    pub(crate) fn read(args: &[String]) -> Result<Options, String> {
        let (mut chrome, mut profile, mut scale) = (None, None, 1.0);
        let mut args = args.iter();
        while let Some(name) = args.next() {
            let value = args.next().ok_or(format!("{name} needs a value"))?;
            match name.as_str() {
                "--chrome" => chrome = Some(PathBuf::from(value)),
                "--profile" => profile = Some(PathBuf::from(value)),
                "--scale" => {
                    let number = value.parse().ok().filter(|n| (1.0..=4.0).contains(n));
                    scale = number.ok_or(format!("--scale can't be {value}"))?;
                }
                _ => return Err(format!("{name} isn't an option of run")),
            }
        }
        Ok(Options {
            chrome: chrome.ok_or("run needs --chrome")?,
            profile: profile.ok_or("run needs --profile")?,
            scale,
        })
    }
}

/// What the loop hears.
enum Heard {
    Chrome(String),
    ChromeGone,
    Joined(ClientId, Mouth),
    Client(ClientId, String),
    ClientGone(ClientId),
}

/// How a client is spoken to.
struct Mouth {
    lines: SyncSender<String>,
    /// Written to after each line, for a thread that waits on more than its lines.
    wake: Option<UnixStream>,
}

impl Mouth {
    /// False: it is gone, or too far behind.
    fn say(&self, line: String) -> bool {
        let said = self.lines.try_send(line).is_ok();
        if let Some(mut wake) = self.wake.as_ref() {
            // Full: it has been woken already.
            let _ = wake.write(&[1]);
        }
        said
    }
}

/// Runs until fuxx or Chrome is gone.
pub(crate) fn run(options: Options) -> Result<(), String> {
    let stdin = std::io::stdin().as_fd().try_clone_to_owned();
    let fuxx = stdin.map(UnixStream::from).map_err(|e| e.to_string())?;
    let (tell, heard) = mpsc::channel();
    crate::find::drop_older(&options.chrome);
    let chrome = Chrome::start(&options, tell.clone())?;
    let mouth = listen_to_fuxx(fuxx, tell.clone())?;
    Meeting {
        chrome: &chrome,
        door: Door::new(tell),
        mux: Mux::default(),
        mouths: HashMap::new(),
    }
    .hold(mouth, &heard);
    chrome.end();
    Ok(())
}

/// fuxx's lines go to the loop, and a thread writes what the loop says.
fn listen_to_fuxx(fuxx: UnixStream, tell: mpsc::Sender<Heard>) -> Result<Mouth, String> {
    let mut to_fuxx = fuxx.try_clone().map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        for line in BufReader::new(fuxx).lines() {
            let Ok(line) = line else { break };
            if tell.send(Heard::Client(FUXX, line)).is_err() {
                return;
            }
        }
        let _ = tell.send(Heard::ClientGone(FUXX));
    });
    let (lines, rx) = mpsc::sync_channel::<String>(BEHIND);
    std::thread::spawn(move || {
        for mut line in rx {
            line.push('\n');
            if to_fuxx.write_all(line.as_bytes()).is_err() {
                return;
            }
        }
    });
    Ok(Mouth { lines, wake: None })
}

struct Meeting<'a> {
    chrome: &'a Chrome,
    door: Door,
    mux: Mux,
    mouths: HashMap<ClientId, Mouth>,
}

impl Meeting<'_> {
    fn hold(&mut self, fuxx: Mouth, heard: &Receiver<Heard>) {
        self.joins(FUXX, fuxx);
        for heard in heard {
            match heard {
                Heard::ChromeGone | Heard::ClientGone(FUXX) => return,
                Heard::Chrome(line) => {
                    let outs = self.mux.chrome_says(&line);
                    self.send(outs);
                }
                Heard::Joined(client, mouth) => self.joins(client, mouth),
                Heard::Client(FUXX, line) if line.starts_with("{\"fuxx\":") => self.open_door(),
                Heard::Client(client, line) => {
                    let outs = self.mux.client_says(client, &line);
                    self.send(outs);
                }
                Heard::ClientGone(client) => self.leaves(client),
            }
            if !self.mouths.contains_key(&FUXX) {
                return;
            }
        }
    }

    fn joins(&mut self, client: ClientId, mouth: Mouth) {
        self.mouths.insert(client, mouth);
        let outs = self.mux.joins(client);
        self.send(outs);
    }

    fn leaves(&mut self, client: ClientId) {
        if self.mouths.remove(&client).is_some() {
            let outs = self.mux.leaves(client);
            self.send(outs);
        }
    }

    fn open_door(&mut self) {
        let answer = match self.door.open() {
            Ok(address) => json!({ "door": address }),
            Err(why) => json!({ "door": null, "error": why }),
        };
        self.send(vec![Out::Client(FUXX, answer.to_string())]);
    }

    fn send(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Chrome(line) => self.chrome.say(line),
                Out::Client(client, line) => {
                    if self.mouths.get(&client).is_some_and(|m| !m.say(line)) {
                        self.leaves(client);
                    }
                }
            }
        }
    }
}

/// `fd` as a stream of its own.
fn stream(fd: OwnedFd) -> std::fs::File {
    std::fs::File::from(fd)
}
