//! Getting Chromium, with a plugin whose helper is a script: what it finds and how its download goes are files beside it.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{AppContext, TestAppContext};

use fuxx_browser_ui::tab::BrowserTab;
use fuxx_plugins::store::{self, Folders};
use fuxx_plugins::test_support::rec;
use fuxx_workspace::model::TabId;

use super::*;
use crate::settings_file::{self, ShotsHome};

const GOOGLE: &str = "Google Chrome";
const OWN: &str = "Chrome for Testing";

/// `find` says what is in `found`; `get` says what is in `lines`, and unless that ends it waits for its stdin to close.
const HELPER: &str = r#"#!/bin/sh
here="$(dirname "$0")"
case "$1" in
find) cat "$here/found" ;;
newest) echo '{"version":"160.0.1.1"}' ;;
get)
  echo begun >> "$here/gets"
  mkdir -p "$3/getting" && echo part > "$3/getting/part.zip"
  cat "$here/lines"
  if grep -q ready "$here/lines"; then cp "$here/after" "$here/found"; exit 0; fi
  if grep -q failed "$here/lines"; then exit 0; fi
  cat > /dev/null
  echo ended >> "$here/ends" ;;
esac
"#;

struct Mac {
    home: PathBuf,
    folders: Folders,
}

impl Mac {
    /// fuxx starts with these lines in its settings file.
    fn new(name: &str, settings: &str, cx: &mut TestAppContext) -> Mac {
        let home = fuxx_base::test_temp::dir(&format!("engine-{name}"));
        let mac = Mac {
            folders: Folders::under(&home),
            home,
        };
        fs::create_dir_all(mac.home.join("fuxx")).unwrap();
        fs::write(mac.home.join("fuxx/config"), settings).unwrap();
        let plugin = mac.folders.plugin(PLUGIN);
        fs::create_dir_all(&plugin).unwrap();
        fs::create_dir_all(mac.folders.data_of(PLUGIN)).unwrap();
        fs::write(plugin.join("helper"), HELPER).unwrap();
        fs::set_permissions(plugin.join("helper"), PermissionsExt::from_mode(0o755)).unwrap();
        let mut record = rec(PLUGIN, true, None, &[]);
        record.repo = REPO.into();
        record.engine = Some("helper".into());
        store::save(&mac.folders, &[record]).unwrap();
        mac.finds(&[]);
        mac.gets("");
        // Its threads are real ones.
        cx.executor().allow_parking();
        mac.starts(cx);
        mac
    }

    fn starts(&self, cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_global(ShotsHome(self.home.clone()));
            settings_file::reload(cx);
            cx.set_global(Plugins {
                records: store::load(&self.folders),
                ..Plugins::default()
            });
            start(cx);
        });
    }

    fn plugin(&self, name: &str) -> PathBuf {
        self.folders.plugin(PLUGIN).join(name)
    }

    /// An app on this Mac, or the downloaded one.
    fn app(&self, name: &str) -> Found {
        let of = match name {
            OWN => self.folders.data_of(PLUGIN).join("chrome/159.0.1.2/app"),
            name => self.home.join("Applications").join(name),
        };
        fs::create_dir_all(of.parent().unwrap()).unwrap();
        fs::write(&of, "").unwrap();
        Found {
            name: name.into(),
            path: of.to_string_lossy().into_owned(),
            version: "159.0.1.2".into(),
            old: false,
        }
    }

    fn write(&self, file: &str, found: &[Found]) {
        let found = found.to_vec();
        let text = serde_json::to_string(&Finds { found }).unwrap();
        fs::write(self.plugin(file), text).unwrap();
    }

    fn finds(&self, found: &[Found]) {
        self.write("found", found);
        self.write("after", found);
    }

    fn gets(&self, lines: &str) {
        fs::write(self.plugin("lines"), lines).unwrap();
    }

    fn begun(&self) -> usize {
        fs::read_to_string(self.plugin("gets")).map_or(0, |t| t.lines().count())
    }

    fn part(&self) -> bool {
        self.folders.data_of(PLUGIN).join("getting").exists()
    }

    fn settings(&self) -> String {
        fs::read_to_string(self.home.join("fuxx/config")).unwrap()
    }
}

fn until(cx: &mut TestAppContext, what: &str, so: impl Fn(&mut TestAppContext) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        cx.run_until_parked();
        if so(cx) {
            return;
        }
        assert!(Instant::now() < deadline, "{what}: {:?}", says(cx));
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn says(cx: &mut TestAppContext) -> Option<Getting> {
    cx.read(|cx| cx.global::<EngineBar>().shows.clone())
}

fn on(cx: &mut TestAppContext) -> Option<PathBuf> {
    cx.read(|cx| cx.try_global::<Chromium>().map(|c| c.setup().chrome))
}

fn pressed(button: Button, cx: &mut TestAppContext) {
    cx.update(|cx| press(button, cx));
    cx.run_until_parked();
}

const HALF: &str = "{\"at\":84000000,\"of\":202000000}\n";

fn half() -> Option<Getting> {
    Some(Getting::Chrome {
        at: 84_000_000,
        of: 202_000_000,
    })
}

#[gpui::test]
fn it_is_offered_until_it_is_answered(cx: &mut TestAppContext) {
    let mac = Mac::new("offer", "", cx);
    mac.finds(&[mac.app(GOOGLE)]);
    assert_eq!(says(cx), Some(Getting::Offer));
    assert_eq!(on(cx), None, "WebKit meanwhile");
    pressed(Button::KeepWebKit, cx);
    assert_eq!(says(cx), None);
    assert!(mac.settings().contains("browser-engine = webkit"));
    mac.starts(cx);
    assert_eq!(says(cx), None, "never again");

    // Its other answer.
    settings(&mac, "", cx);
    assert_eq!(says(cx), Some(Getting::Offer));
    pressed(Button::Enable, cx);
    until(cx, "a Chrome is there", |cx| on(cx).is_some());
    assert_eq!(says(cx), None);
    assert_eq!(mac.begun(), 0, "nothing is downloaded with a Chrome there");
    mac.starts(cx);
    until(cx, "after a restart", |cx| on(cx).is_some());
    assert_eq!(says(cx), None, "never again");
}

/// The settings file is changed by hand, and read again.
fn settings(mac: &Mac, text: &str, cx: &mut TestAppContext) {
    fs::write(mac.home.join("fuxx/config"), text).unwrap();
    cx.update(settings_file::reload);
    cx.run_until_parked();
}

#[gpui::test]
fn with_no_chrome_one_is_downloaded(cx: &mut TestAppContext) {
    let mac = Mac::new("downloads", "", cx);
    let own = mac.app(OWN);
    mac.write("after", std::slice::from_ref(&own));
    mac.gets(&format!(
        "{HALF}{{\"ready\":{{\"path\":\"{}\",\"version\":\"159.0.1.2\"}}}}\n",
        own.path
    ));
    pressed(Button::Enable, cx);
    until(cx, "it is ready", |cx| on(cx).is_some());
    assert_eq!(on(cx), Some(own.path.into()));
    assert_eq!(says(cx), None);
    assert_eq!(mac.begun(), 1);
}

#[gpui::test]
fn one_too_old_is_as_none(cx: &mut TestAppContext) {
    let mac = Mac::new("old", "", cx);
    let old = Found {
        old: true,
        ..mac.app(GOOGLE)
    };
    mac.finds(&[old]);
    mac.gets(HALF);
    pressed(Button::Enable, cx);
    until(cx, "one is downloaded", |cx| says(cx) == half());
}

/// Either way out of a download leaves nothing of it.
#[gpui::test]
fn cancel_and_keep_webkit_leave_no_part(cx: &mut TestAppContext) {
    let mac = Mac::new("cancel", "", cx);
    mac.gets(HALF);
    pressed(Button::Enable, cx);
    until(cx, "it is on its way", |cx| says(cx) == half());
    assert!(mac.part());
    pressed(Button::Cancel, cx);
    assert_eq!(says(cx), None);
    assert!(mac.settings().contains("browser-engine = webkit"));
    until(cx, "the part is gone", |_| !mac.part());
    assert!(mac.plugin("ends").exists(), "and its download ended");

    let failed = "{\"failed\":{\"lost\":{\"at\":84000000,\"of\":202000000}}}\n";
    mac.gets(&format!("{HALF}{failed}"));
    settings(&mac, "browser-engine = chromium", cx);
    let lost = Getting::ChromeFailed(Failed::Lost {
        at: 84_000_000,
        of: Some(202_000_000),
    });
    until(cx, "it failed", |cx| says(cx) == Some(lost.clone()));
    assert!(mac.part(), "to carry on from");
    pressed(Button::KeepWebKit, cx);
    until(cx, "the part is gone", |_| !mac.part());
    assert_eq!((says(cx), on(cx)), (None, None));
}

#[gpui::test]
fn try_again_goes_on(cx: &mut TestAppContext) {
    let mac = Mac::new("again", "", cx);
    mac.gets("{\"failed\":\"damaged\"}\n");
    pressed(Button::Enable, cx);
    let damaged = Some(Getting::ChromeFailed(Failed::Damaged));
    until(cx, "it failed", |cx| says(cx) == damaged);
    mac.gets(HALF);
    pressed(Button::TryAgain, cx);
    until(cx, "again", |cx| says(cx) == half());
    assert_eq!(mac.begun(), 2);
}

/// A helper that ends without a word can't leave the bar as it is for ever.
#[gpui::test]
fn a_helper_that_can_t_say_why_failed_too(cx: &mut TestAppContext) {
    let mac = Mac::new("mute", "", cx);
    fs::write(mac.plugin("helper"), "#!/bin/sh\nexit 1\n").unwrap();
    pressed(Button::Enable, cx);
    let failed = Some(Getting::ChromeFailed(Failed::WontStart));
    until(cx, "it failed", |cx| says(cx) == failed);
}

/// It is fuxx's, not a tab's; and it is over with fuxx.
#[gpui::test]
fn it_goes_on_without_its_tab_and_ends_with_fuxx(cx: &mut TestAppContext) {
    let mac = Mac::new("quits", "", cx);
    mac.gets(HALF);
    let tab = cx.new(|cx| BrowserTab::new(TabId(1), None, false, cx));
    pressed(Button::Enable, cx);
    until(cx, "it is on its way", |cx| says(cx) == half());
    cx.update(|_| drop(tab));
    cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(100));
    assert!(!mac.plugin("ends").exists());
    assert_eq!(says(cx), half());

    // fuxx quits, and starts again.
    cx.update(|cx| drop(cx.remove_global::<EngineHost>()));
    until(cx, "its download ended", |_| mac.plugin("ends").exists());
    mac.starts(cx);
    until(cx, "it was looked for", |cx| {
        says(cx) == Some(Getting::NotYet)
    });
    assert_eq!(on(cx), None);
    assert_eq!(mac.begun(), 1, "nothing starts by itself");
    pressed(Button::Download, cx);
    until(cx, "asked for, it does", |cx| says(cx) == half());
}

#[gpui::test]
fn a_chosen_browser_that_is_gone_isn_t_replaced_unasked(cx: &mut TestAppContext) {
    let mac = Mac::new("gone", "", cx);
    let (google, edge) = (mac.app(GOOGLE), mac.app("Microsoft Edge"));
    mac.finds(&[google.clone(), edge.clone()]);
    let chosen = format!(
        "browser-engine = chromium\nbrowser-chromium-app = {}\n",
        edge.path
    );
    settings(&mac, &chosen, cx);
    until(cx, "it is on Edge", |cx| {
        on(cx) == Some(edge.path.clone().into())
    });
    // Edge is uninstalled while fuxx runs: the next tab finds out.
    fs::remove_file(&edge.path).unwrap();
    mac.finds(&[google]);
    cx.update(before_a_tab);
    until(cx, "it is gone", |cx| says(cx) == Some(Getting::NotYet));
    assert_eq!(on(cx), None, "on WebKit");
}

/// A tab opened meanwhile, by you or an agent, is WebKit's at once; only while a Chrome is looked for does it wait.
#[gpui::test]
fn a_tab_waits_only_while_one_is_looked_for(cx: &mut TestAppContext) {
    let mac = Mac::new("waits", "browser-engine = chromium", cx);
    assert!(cx.read(|cx| cx.global::<EngineBar>().looks));
    until(cx, "it was looked for", |cx| {
        says(cx) == Some(Getting::NotYet)
    });
    assert!(!cx.read(|cx| cx.global::<EngineBar>().looks));
    mac.gets(HALF);
    pressed(Button::Download, cx);
    assert!(!cx.read(|cx| cx.global::<EngineBar>().looks));
    until(cx, "it is on its way", |cx| says(cx) == half());
    assert_eq!(on(cx), None);
}

#[gpui::test]
fn a_plugin_that_goes_takes_chromium_with_it(cx: &mut TestAppContext) {
    let mac = Mac::new("uninstalled", "browser-engine = chromium", cx);
    mac.finds(&[mac.app(GOOGLE)]);
    pressed(Button::TryAgain, cx);
    until(cx, "it is there", |cx| on(cx).is_some());
    cx.update(|cx| {
        engine_goes("another", cx);
        assert!(cx.has_global::<Chromium>());
        engine_goes(PLUGIN, cx);
    });
    cx.run_until_parked();
    assert_eq!((says(cx), on(cx)), (None, None));
    assert!(mac.settings().contains("browser-engine = webkit"));

    // Turned off in Settings: the same.
    settings(&mac, "browser-engine = chromium", cx);
    until(cx, "it is there again", |cx| on(cx).is_some());
    cx.update(|cx| cx.global_mut::<Plugins>().records[0].enabled = false);
    cx.run_until_parked();
    assert_eq!(on(cx), None);
    assert!(mac.settings().contains("browser-engine = webkit"));
}

/// The one downloaded in place of yours, and a newer one of it: tabs stay on what there is, whatever comes of it.
#[gpui::test]
fn another_browser_is_got_beside_the_one_in_use(cx: &mut TestAppContext) {
    let mac = Mac::new("another", "", cx);
    let google = mac.app(GOOGLE);
    mac.finds(std::slice::from_ref(&google));
    pressed(Button::Enable, cx);
    until(cx, "it is there", |cx| on(cx).is_some());
    let rows = cx.read(browsers);
    let names: Vec<&str> = rows.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(names, ["Google Chrome 159", "Chrome for Testing"]);
    assert!(rows[0].chosen && !rows[1].chosen);

    mac.gets(HALF);
    cx.update(|cx| pick_browser(1, cx));
    until(cx, "it is on its way", |cx| says(cx) == half());
    assert_eq!(on(cx), Some(google.path.clone().into()), "still in use");
    pressed(Button::Cancel, cx);
    assert_eq!(on(cx), Some(google.path.clone().into()));
    assert!(mac.settings().contains("browser-engine = chromium"));
    until(cx, "the part is gone", |_| !mac.part());

    let own = mac.app(OWN);
    mac.write("after", &[google, own.clone()]);
    let ready = format!(
        "{{\"ready\":{{\"path\":\"{}\",\"version\":\"159.0.1.2\"}}}}\n",
        own.path
    );
    mac.gets(&ready);
    cx.update(|cx| pick_browser(1, cx));
    until(cx, "it is in use", |cx| {
        on(cx) == Some(own.path.clone().into())
    });
    assert!(cx.read(browsers)[1].chosen);

    assert!(!cx.read(update_due));
    cx.executor().advance_clock(FIRST_CHECK);
    until(cx, "a newer one is out", |cx| cx.read(update_due));
}

#[test]
fn what_is_chosen_is_the_first_unless_one_was_picked() {
    let data = Path::new("/data");
    let of = |path: &str, old| Found {
        name: "x".into(),
        path: path.into(),
        version: "1".into(),
        old,
    };
    let found = [
        of("/a", true),
        of("/b", false),
        of("/data/chrome/2/app", false),
    ];
    let path =
        |app: Option<&str>| chosen(&found, app.map(Path::new), data).map(|f| f.path.as_str());
    assert_eq!(path(None), Some("/b"), "the first that isn't too old");
    assert_eq!(path(Some("/a")), None);
    assert_eq!(path(Some("/gone")), None);
    // Its folder is named by its version, which an update changes.
    assert_eq!(path(Some("/data/chrome/1/app")), Some("/data/chrome/2/app"));
}

/// WebKit was chosen while a Chrome was being looked for: what is found then changes nothing.
#[gpui::test]
fn an_answer_that_comes_too_late_says_nothing(cx: &mut TestAppContext) {
    let mac = Mac::new("late", "", cx);
    mac.finds(&[mac.app(GOOGLE)]);
    cx.update(|cx| look(true, cx));
    cx.update(|cx| press(Button::KeepWebKit, cx));
    cx.run_until_parked();
    assert_eq!((says(cx), on(cx)), (None, None));
}

/// A plugin of that name from anywhere else is not run by pressing fuxx's button.
#[gpui::test]
fn only_fuxx_s_own_plugin_is_run(cx: &mut TestAppContext) {
    let mac = Mac::new("theirs", "browser-engine = chromium", cx);
    mac.finds(&[mac.app(GOOGLE)]);
    let mut records = store::load(&mac.folders);
    records[0].repo = "someone/fuxx-chromium".into();
    store::save(&mac.folders, &records).unwrap();
    mac.starts(cx);
    cx.run_until_parked();
    assert_eq!((says(cx), on(cx)), (Some(Getting::NotYet), None));
}
