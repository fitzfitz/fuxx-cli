//! Every way a download can go, on a server of this test's and a Chrome that is a script.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

use fuxx_browser::getting::{Failed, Line};

use super::*;

const VERSION: &str = "159.0.1.2";
const RUNS: &str = "#!/bin/sh\necho Google Chrome for Testing 159.0.1.2\n";
const PLENTY: u64 = 10_000_000_000;

/// What the server does next.
#[derive(Clone, Default)]
struct Serves {
    zip: Vec<u8>,
    version: String,
    /// In place of the real one.
    md5: Option<String>,
    list: Option<String>,
    /// Every answer for the file is this error.
    error: Option<u16>,
    /// The connection drops after this many bytes of an answer.
    cut: Option<usize>,
    /// It goes silent there instead.
    stalls: bool,
    ignores_range: bool,
    /// What it was asked for: the path and its `Range`.
    asked: Vec<(String, String)>,
}

struct Case {
    to: PathBuf,
    list: String,
    serves: Arc<Mutex<Serves>>,
    said: Vec<Line>,
    free: Vec<u64>,
    curl: PathBuf,
}

/// A zip as Chrome for Testing's: `chrome-mac-arm64/Google Chrome for Testing.app/…`, its program `script`.
fn chrome_zip(dir: &Path, script: &str) -> Vec<u8> {
    let program = dir.join("zipped/chrome-mac-arm64").join(OWN_PROGRAM);
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
    // Something that doesn't shrink, so there is a middle to stop in.
    let mut n = 1u32;
    let noise: Vec<u8> = (0..200_000)
        .map(|_| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (n >> 24) as u8
        })
        .collect();
    std::fs::write(dir.join("zipped/chrome-mac-arm64/noise"), noise).unwrap();
    let zip = dir.join("made.zip");
    let done = std::process::Command::new("/usr/bin/ditto")
        .args(["-c", "-k"])
        .arg(dir.join("zipped"))
        .arg(&zip)
        .status();
    assert!(done.unwrap().success());
    std::fs::read(&zip).unwrap()
}

fn answers(mut to: TcpStream, serves: &Mutex<Serves>, base: &str) {
    let mut asked = BufReader::new(to.try_clone().unwrap()).lines();
    let first = asked.next().unwrap().unwrap_or_default();
    let mut range = String::new();
    for line in asked.map_while(Result::ok).take_while(|l| !l.is_empty()) {
        if let Some(r) = line.to_lowercase().strip_prefix("range: bytes=") {
            range = r.to_string();
        }
    }
    let mut words = first.split(' ');
    let (method, path) = (words.next().unwrap(), words.next().unwrap_or("/"));
    let mut now = serves.lock().unwrap();
    now.asked.push((format!("{method} {path}"), range.clone()));
    let s = now.clone();
    drop(now);
    if path == "/list" {
        let list = s.list.unwrap_or_else(|| {
            let url = format!("{base}/{}/chrome.zip", s.version);
            format!(
                r#"{{"channels":{{"Stable":{{"version":"{}","downloads":{{"chrome":[
                {{"platform":"linux64","url":"{base}/no"}},{{"platform":"mac-arm64","url":"{url}"}}]}}}}}}}}"#,
                s.version
            )
        });
        let _ = write!(
            to,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{list}",
            list.len()
        );
        return;
    }
    if let Some(code) = s.error {
        let _ = write!(
            to,
            "HTTP/1.1 {code} No\r\nContent-Length: 2\r\nConnection: close\r\n\r\nno"
        );
        return;
    }
    let from: usize = range.trim_end_matches('-').parse().unwrap_or(0);
    let from = if s.ignores_range { 0 } else { from };
    let (status, body) = match from {
        0 => ("200 OK", &s.zip[..]),
        _ => ("206 Partial Content", &s.zip[from..]),
    };
    let md5 = s.md5.unwrap_or_else(|| md5_of_bytes(&s.zip));
    let _ = write!(
        to,
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nx-goog-hash: crc32c=AAAAAA==\r\nx-goog-hash: md5={md5}\r\n\
         Content-Range: bytes {from}-{}/{}\r\nConnection: close\r\n\r\n",
        body.len(),
        s.zip.len() - 1,
        s.zip.len()
    );
    if method == "HEAD" {
        return;
    }
    let _ = to.write_all(&body[..s.cut.unwrap_or(body.len()).min(body.len())]);
    let _ = to.flush();
    if s.stalls {
        std::thread::sleep(Duration::from_secs(4));
    }
}

fn md5_of_bytes(bytes: &[u8]) -> String {
    let mut child = std::process::Command::new("/usr/bin/openssl")
        .args(["dgst", "-md5", "-binary"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    fuxx_base::text::base64(&child.wait_with_output().unwrap().stdout)
}

impl Case {
    fn new(name: &str, script: &str) -> Case {
        let dir = fuxx_base::test_temp::dir(&format!("chromium-get-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        let serves = Arc::new(Mutex::new(Serves {
            zip: chrome_zip(&dir, script),
            version: VERSION.into(),
            ..Default::default()
        }));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (theirs, at) = (serves.clone(), base.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (theirs, at) = (theirs.clone(), at.clone());
                std::thread::spawn(move || answers(stream, &theirs, &at));
            }
        });
        Case {
            to: dir.join("data"),
            list: format!("{base}/list"),
            serves,
            said: vec![],
            free: vec![PLENTY],
            curl: CURL.into(),
        }
    }

    fn set(&self, change: impl FnOnce(&mut Serves)) {
        change(&mut self.serves.lock().unwrap());
    }

    fn get(&mut self) -> Result<Ready, Failed> {
        let mut free = std::mem::take(&mut self.free).into_iter().peekable();
        let mut room = |_: &Path| match free.next() {
            Some(last) if free.peek().is_none() => {
                free = vec![last].into_iter().peekable();
                Some(last)
            }
            next => next,
        };
        let said = &mut self.said;
        let got = Getting {
            to: &self.to,
            list: &self.list,
            platform: "mac-arm64",
            curl: &self.curl,
            silence: 1,
            room: &mut room,
            say: &mut |line| said.push(line),
        }
        .get();
        self.free = vec![PLENTY];
        got
    }

    /// How much of the file is kept.
    fn part(&self) -> usize {
        let part = self.to.join(GETTING).join(PART);
        std::fs::metadata(part).map_or(0, |m| m.len() as usize)
    }

    /// Everything there is in the plugin's folder.
    fn left(&self) -> Vec<String> {
        let names = std::fs::read_dir(&self.to).into_iter().flatten().flatten();
        names
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn asked(&self) -> Vec<(String, String)> {
        std::mem::take(&mut self.serves.lock().unwrap().asked)
    }
}

fn runs(ready: &Ready) -> bool {
    std::process::Command::new(&ready.path)
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn a_chrome_is_downloaded_and_ran_before_it_is_there() {
    let mut case = Case::new("whole", RUNS);
    let ready = case.get().unwrap();
    assert_eq!(ready.version, VERSION);
    assert!(ready.path.starts_with(&*case.to.to_string_lossy()));
    assert!(runs(&ready));
    assert_eq!(case.left(), [CHROMES], "nothing of the download is left");
    let size = case.serves.lock().unwrap().zip.len() as u64;
    let last = case.said.last();
    assert_eq!(last, Some(&Line::At { at: size, of: size }));
}

/// The design's table, row by row: what is said, and what is on disk after.
#[test]
fn every_bad_download() {
    // Nobody answers.
    let mut case = Case::new("offline", RUNS);
    case.list = "http://127.0.0.1:1/list".into();
    assert_eq!(case.get(), Err(Failed::Lost { at: 0, of: None }));
    assert_eq!(case.part(), 0);

    // It drops midway, or goes silent there.
    for stalls in [false, true] {
        let mut case = Case::new(&format!("drops-{stalls}"), RUNS);
        case.set(|s| (s.cut, s.stalls) = (Some(80_000), stalls));
        let of = Some(case.serves.lock().unwrap().zip.len() as u64);
        assert_eq!(case.get(), Err(Failed::Lost { at: 80_000, of }));
        assert_eq!(case.part(), 80_000);
    }

    // The server refuses, before anything came and after.
    let mut case = Case::new("refuses", RUNS);
    case.set(|s| s.error = Some(503));
    assert_eq!(case.get(), Err(Failed::Server(503)));
    case.set(|s| (s.error, s.cut) = (None, Some(80_000)));
    assert!(case.get().is_err());
    case.set(|s| s.error = Some(503));
    assert_eq!(case.get(), Err(Failed::Server(503)));
    assert_eq!(case.part(), 80_000, "kept, to carry on from");

    // Not enough room: before it starts, and before it is unpacked.
    let mut case = Case::new("no-room", RUNS);
    case.free = vec![400_000_000];
    assert_eq!(case.get(), Err(Failed::NoRoom { free: 400_000_000 }));
    assert!(case.left().is_empty(), "{:?}", case.left());
    assert!(
        !case
            .asked()
            .iter()
            .any(|(what, _)| what.starts_with("GET /1")),
        "nothing was downloaded"
    );
    case.free = vec![PLENTY, 400_000_000];
    assert_eq!(case.get(), Err(Failed::NoRoom { free: 400_000_000 }));
    assert!(case.left().is_empty(), "{:?}", case.left());

    // The disk fills up midway: curl can't write.
    let mut case = Case::new("disk-full", RUNS);
    let full = case.to.with_file_name("curl");
    let script =
        format!("#!/bin/sh\ncase \"$*\" in *{PART}*) exit 23;; esac\nexec {CURL} \"$@\"\n");
    std::fs::write(&full, script).unwrap();
    std::fs::set_permissions(&full, PermissionsExt::from_mode(0o755)).unwrap();
    case.curl = full;
    assert_eq!(case.get(), Err(Failed::DiskFull));
    assert!(case.left().is_empty(), "{:?}", case.left());

    // It isn't what the server said it is.
    let mut case = Case::new("damaged", RUNS);
    case.set(|s| s.md5 = Some("Y9VfEc3ruqUGjXdEEQlbsw==".into()));
    assert_eq!(case.get(), Err(Failed::Damaged));
    assert!(case.left().is_empty(), "{:?}", case.left());

    // It is, and yet no archive.
    let mut case = Case::new("no-zip", RUNS);
    case.set(|s| s.zip = vec![7; 100_000]);
    assert_eq!(case.get(), Err(Failed::Damaged));
    assert!(case.left().is_empty(), "{:?}", case.left());

    // It won't start.
    let mut case = Case::new("wont-start", "#!/bin/sh\nexit 1\n");
    assert_eq!(case.get(), Err(Failed::WontStart));
    assert!(case.left().is_empty(), "{:?}", case.left());

    // It starts, and is something else.
    let mut case = Case::new("another", "#!/bin/sh\necho Another 1.0\n");
    assert_eq!(case.get(), Err(Failed::WontStart));
    assert!(case.left().is_empty(), "{:?}", case.left());
}

#[test]
fn it_carries_on() {
    let mut case = Case::new("carries-on", RUNS);
    case.set(|s| s.cut = Some(80_000));
    assert!(case.get().is_err());
    case.asked();
    case.set(|s| s.cut = None);
    assert!(runs(&case.get().unwrap()));
    let asked = case.asked();
    assert_eq!(
        asked,
        [(format!("GET /{VERSION}/chrome.zip"), "80000-".to_string())],
        "the rest and nothing else"
    );
}

#[test]
fn a_newer_version_meanwhile() {
    let mut case = Case::new("newer", RUNS);
    case.set(|s| s.cut = Some(80_000));
    assert!(case.get().is_err());
    // Two files are never mixed: the one that was begun is finished.
    case.set(|s| (s.cut, s.version) = (None, "160.0.0.0".into()));
    assert_eq!(case.get().unwrap().version, VERSION);
}

#[test]
fn one_that_is_gone_begins_anew() {
    let mut case = Case::new("gone", RUNS);
    case.set(|s| s.cut = Some(80_000));
    assert!(case.get().is_err());
    case.set(|s| s.error = Some(404));
    case.asked();
    assert_eq!(case.get(), Err(Failed::Server(404)));
    let asked: Vec<String> = case.asked().into_iter().map(|(what, _)| what).collect();
    assert!(asked.contains(&"GET /list".to_string()), "{asked:?}");
    assert_eq!(case.part(), 0);
}

#[test]
fn a_login_page_in_place_of_the_list_is_no_connection() {
    let mut case = Case::new("login", RUNS);
    case.set(|s| s.list = Some("<html>Sign in to the hotel's Wi-Fi</html>".into()));
    assert_eq!(case.get(), Err(Failed::Lost { at: 0, of: None }));
}

#[test]
fn a_server_that_ignores_the_range_starts_over() {
    let mut case = Case::new("no-range", RUNS);
    case.set(|s| s.cut = Some(80_000));
    assert!(case.get().is_err());
    case.set(|s| (s.cut, s.ignores_range) = (None, true));
    assert!(runs(&case.get().unwrap()));
}

/// The list is Google's, but what it names becomes a folder and an address.
#[test]
fn a_list_can_t_name_anything_but_a_version_and_a_safe_address() {
    let list = |version: &str, url: &str| {
        let text = format!(
            r#"{{"channels":{{"Stable":{{"version":"{version}","downloads":{{"chrome":[
            {{"platform":"mac-arm64","url":"{url}"}}]}}}}}}}}"#
        );
        newest_in(&text, "mac-arm64", "https://google.test/list")
    };
    assert!(list("159.0.1.2", "https://google.test/chrome.zip").is_some());
    assert!(list("../../x", "https://google.test/chrome.zip").is_none());
    assert!(list("159.0.1.2", "http://google.test/chrome.zip").is_none());
    assert!(list("159.0.1.2", "file:///etc/hosts").is_none());
}

#[test]
fn the_newest_version_is_said_without_downloading_it() {
    let case = Case::new("newest", RUNS);
    let newest = |case: &Case| newest_at(&case.list, "mac-arm64");
    assert_eq!(newest(&case), Ok(VERSION.to_string()));
    assert_eq!(case.serves.lock().unwrap().asked.len(), 1, "only the list");
    case.set(|s| s.list = Some("<html>Sign in</html>".into()));
    assert!(newest(&case).is_err());
}
