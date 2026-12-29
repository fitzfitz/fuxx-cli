//! What a popped-out page asks, in macOS's own box on its window: such a page has no strip.
//! Must not: keep a question; the page's delegate does.

use block2::RcBlock;
use objc2::MainThreadOnly;
use objc2::rc::{Retained, Weak};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSAlertThirdButtonReturn, NSModalResponse, NSTextField,
};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};

use fuxx_browser::dialog::{Asks, Dialog, Reply};

use super::bar::TopBar;
use crate::webkit::page::delegate::BrowserDelegate;

const FIELD: NSSize = NSSize::new(260.0, 24.0);

/// Show what `page` asks now, in place of what it asked before.
pub(crate) fn follow(bar: &TopBar, page: &BrowserDelegate) {
    let Some(window) = bar.page_window() else {
        return;
    };
    let Some(front) = page.to_show() else { return };
    if let Some(sheet) = window.attachedSheet() {
        window.endSheet(&sheet);
    }
    let Some((id, dialog)) = front else { return };
    let (alert, field) = box_for(&dialog, bar.mtm());
    let page = Weak::from(page);
    // The block holds the box until it is answered, as AppKit doesn't say it does.
    let held = alert.clone();
    let done = RcBlock::new(move |response: NSModalResponse| {
        let _ = &held;
        let typed = field.as_ref().map(|f| f.stringValue().to_string());
        if let Some(page) = page.load() {
            page.reply_to(id, &reply_of(response, typed));
        }
    });
    alert.beginSheetModalForWindow_completionHandler(&window, Some(&done));
}

/// The box for `dialog`, and the field to type in.
pub(crate) fn box_for(
    dialog: &Dialog,
    mtm: MainThreadMarker,
) -> (Retained<NSAlert>, Option<Retained<NSTextField>>) {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(&dialog.title()));
    alert.setInformativeText(&NSString::from_str(&dialog.words));
    // In the order `reply_of` reads them.
    alert.addButtonWithTitle(&NSString::from_str("OK"));
    if dialog.asks != Asks::Alert || dialog.insists {
        alert.addButtonWithTitle(&NSString::from_str("Cancel"));
    }
    if dialog.insists {
        alert.addButtonWithTitle(&NSString::from_str("Stop asking"));
    }
    let field = match &dialog.asks {
        Asks::Prompt { text } => {
            let frame = NSRect::new(NSPoint::new(0.0, 0.0), FIELD);
            let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
            field.setStringValue(&NSString::from_str(text));
            alert.setAccessoryView(Some(&field));
            alert.window().setInitialFirstResponder(Some(&field));
            Some(field)
        }
        _ => None,
    };
    (alert, field)
}

/// The answer a button gives; a box taken away without one is a No.
fn reply_of(response: NSModalResponse, typed: Option<String>) -> Reply {
    if response == NSAlertFirstButtonReturn {
        Reply::Accept(typed)
    } else if response == NSAlertThirdButtonReturn {
        Reply::Stop
    } else {
        Reply::Dismiss
    }
}

#[cfg(test)]
#[path = "question_tests.rs"]
mod tests;
