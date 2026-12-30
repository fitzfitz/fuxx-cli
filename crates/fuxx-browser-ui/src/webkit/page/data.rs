//! Where pages keep their cookies, logins and site data: on disk, or only for this run. Must not: decide which.

use std::cell::{Cell, OnceCell};

use block2::RcBlock;
use futures::channel::oneshot;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::{NSDate, NSSet};
use objc2_web_kit::{WKWebsiteDataStore, WKWebsiteDataTypeMemoryCache};

thread_local! {
    /// The run's one in-memory data store (`browser-keep-data = off`), made on first use. Only
    /// the main thread ever fills it.
    static RUN_STORE: OnceCell<Retained<WKWebsiteDataStore>> = const { OnceCell::new() };
}

/// The data store a new browser window uses. `keep` (`browser-keep-data = on`): WebKit's default
/// store, saved on disk, so cookies and logins come back next run. Otherwise the run's one
/// in-memory store, shared by every window opened while the setting is off: nothing is written
/// to disk, and it all goes when fuxx quits.
pub(crate) fn data_store(keep: bool, mtm: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
    // SAFETY: main thread (the marker); plain WebKit class methods.
    unsafe {
        if keep {
            WKWebsiteDataStore::defaultDataStore(mtm)
        } else {
            RUN_STORE.with(|store| {
                store
                    .get_or_init(|| WKWebsiteDataStore::nonPersistentDataStore(mtm))
                    .clone()
            })
        }
    }
}

/// Delete everything the default (saved) data store holds, of every kind: cookies, logins, site
/// storage, caches. Returns at once; WebKit deletes in the background and the receiver answers
/// when it is done.
pub fn forget_saved_data(mtm: MainThreadMarker) -> oneshot::Receiver<()> {
    let (tx, rx) = oneshot::channel();
    let tx = Cell::new(Some(tx));
    let done = RcBlock::new(move || {
        eprintln!("[fuxx] browser: saved data deleted");
        if let Some(tx) = tx.take() {
            let _ = tx.send(());
        }
    });
    // SAFETY: main thread (the marker); WebKit copies the block and calls it once, on the main
    // thread.
    unsafe {
        WKWebsiteDataStore::defaultDataStore(mtm)
            .removeDataOfTypes_modifiedSince_completionHandler(
                &WKWebsiteDataStore::allWebsiteDataTypes(mtm),
                &NSDate::distantPast(),
                &done,
            );
    }
    rx
}

/// Forget the stylesheets, scripts and images `store`'s pages keep in memory (nothing else: cookies, logins and site data
/// stay), then call `then`: the next page reads them afresh.
pub(crate) fn forget_read_files(store: &WKWebsiteDataStore, then: impl Fn() + 'static) {
    let done = RcBlock::new(then);
    // SAFETY: main thread (the store's); WebKit copies the block and calls it once, on the main thread.
    unsafe {
        store.removeDataOfTypes_modifiedSince_completionHandler(
            &NSSet::setWithObject(WKWebsiteDataTypeMemoryCache),
            &NSDate::distantPast(),
            &done,
        );
    }
}
