//! The app's side of the background service's `DaemonHost` (Arch 2b): banners through
//! `notifier` (native from the app bundle, else `osascript`), the banner sound, clicks heard
//! through `native_notify`, and opening fuxx with `open -b`.

use fuxx_term::daemon::{DaemonHost, Terminal};
use fuxx_ui::platform::native_notify::{self, About};

/// What `fuxx daemon run` gives the service.
pub struct AppHost;

impl DaemonHost for AppHost {
    fn banner(&self, summary: &str, body: &str, about: Terminal) {
        crate::notifier::fire(summary, "", body, Some(About::Terminal(about)));
    }

    fn banner_sound(&self) {
        fuxx_ui::platform::sounds::play_banner_detached();
    }

    /// From the app bundle and on the main thread only, otherwise nothing happens. The service
    /// posts only terminals' banners.
    fn hear_clicks(&self, on_click: Box<dyn Fn(Option<Terminal>) + Send + Sync>) {
        native_notify::hear_clicks(move |about| on_click(about.and_then(About::terminal)));
    }

    /// From the app bundle only. On its own thread; never waits or panics.
    fn open_fuxx(&self) {
        if !native_notify::is_bundled() {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("fuxx-daemon-open".into())
            .spawn(|| {
                if !fuxx_base::proc::open(["-b", native_notify::BUNDLE_ID]) {
                    log(format!("open -b {} failed", native_notify::BUNDLE_ID));
                }
            });
        if spawned.is_err() {
            log("no thread to open fuxx".into());
        }
    }
}

/// As the service logs (its `log!`).
fn log(line: String) {
    eprintln!("[fuxx daemon] {line}");
}
