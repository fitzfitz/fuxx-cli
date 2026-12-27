//! The self-test's part on the browser window's top bar: its items, its field, its looks, its keys.

use gpui::BackgroundExecutor;
use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{AnyThread, MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSAppearanceCustomization, NSApplication, NSBitmapImageFileType, NSBitmapImageRep,
    NSDeviceRGBColorSpace, NSEvent, NSEventModifierFlags, NSEventType, NSGraphicsContext, NSImage,
    NSImageView, NSResponder, NSToolbarItem, NSView, NSWindow, NSWindowTitleVisibility,
    NSWindowToolbarStyle,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSString, NSUserDefaults};
use serde_json::{Value, json};

use crate::window::{BarLook, Browser, WINDOW_SIZE, bar_look};
use fuxx_base::config as settings;
use fuxx_ui::theme::{self, Theme};

use super::*;

/// The top bar of a fresh browser: its items, the address field (Enter, a refused address,
/// Escape, ⌘L), the buttons' states over two navigations and back, the loading line, the
/// light and dark looks, and the address field turned off and on again. Saves a picture of the
/// window in each look next to the screenshot.
#[expect(
    clippy::too_many_lines,
    reason = "the self-test's steps, in the order they must run"
)]
pub(super) async fn probe_bar(
    mtm: MainThreadMarker,
    ex: &BackgroundExecutor,
    base: &str,
) -> Result<Value, String> {
    let (home, x) = (format!("{base}/"), format!("{base}/x"));
    let dark = bar_look(&theme_named("Catppuccin Mocha"), true);
    let light = bar_look(&theme_named("Catppuccin Latte"), true);
    let b = Browser::offscreen(mtm, false, &dark);
    b.set_title("probe \u{2014} page two");
    let window = &b.window;

    let items = bar_items(&b);
    check(
        items
            == [
                "fuxx.back",
                "fuxx.forward",
                "fuxx.reload",
                "fuxx.address",
                "fuxx.mark",
            ],
        "the bar's items",
        &items,
    )?;
    // fuxx's mark: a picture, not a button; saved to look at (the window's own picture can't
    // show the toolbar's glass).
    let mark = mark_of(&b)?;
    check(
        !mark["clickable"].as_bool().unwrap_or(true)
            && !mark["bordered"].as_bool().unwrap_or(true)
            && !mark["editable"].as_bool().unwrap_or(true)
            && mark["size"] == json!([18.0, 18.0]),
        "the mark",
        &mark,
    )?;
    let compact = window.toolbarStyle() == NSWindowToolbarStyle::UnifiedCompact;
    let title_hidden = window.titleVisibility() == NSWindowTitleVisibility::Hidden;
    check(
        compact && title_hidden,
        "a compact bar, no title",
        &(compact, title_hidden),
    )?;
    let content = window.contentView().map(|v| v.frame().size);
    check(content == Some(WINDOW_SIZE), "the content size", &content)?;
    check(
        page_has_keyboard(&b),
        "the page has the keyboard at first",
        &(),
    )?;
    // A window never shown can't be seen: its loading doesn't speed up the browser check.
    let seen = b.can_be_seen();
    check(!seen, "a hidden window can't be seen", &seen)?;
    // A copy the toolbar asks for but won't show (as for a customisation palette) is left
    // alone: the bar's buttons and its field stay the ones in the bar.
    palette_copies(&b)?;
    let field_in_bar = bar_item(&b, "fuxx.address")?.view().is_some_and(|v| {
        let field: &NSView = b.bar.field();
        std::ptr::eq(&*v, field)
    });
    check(field_in_bar, "the field stays in the bar", &())?;
    let fresh = buttons_now(&b);
    check(
        fresh == (false, false, "Reload".into()),
        "fresh buttons",
        &fresh,
    )?;

    // Enter in the field opens what was typed, as agents' addresses are checked.
    let host = base.trim_start_matches("http://");
    type_in_field(&b, &format!("{host}/"), sel!(insertNewline:))?;
    let after_enter = (
        b.state().loading,
        buttons_now(&b).2,
        !b.bar.line().isHidden(),
    );
    let entered = settle(&b, ex, |s| !s.loading && s.url == home).await?;
    check(
        page_has_keyboard(&b),
        "Enter gives the page the keyboard",
        &(),
    )?;
    b.refresh_bar();
    let field_after = b.bar.field().stringValue().to_string();
    check(
        field_after == home,
        "the field shows the page",
        &field_after,
    )?;
    let line_idle = b.bar.line().isHidden();
    check(line_idle, "no loading line once loaded", &())?;
    type_in_field(&b, &format!("{host}/x"), sel!(insertNewline:))?;
    settle(&b, ex, |s| !s.loading && s.url == x).await?;
    b.refresh_bar();
    let two_pages = buttons_now(&b);
    check(
        two_pages == (true, false, "Reload".into()),
        "after two pages",
        &two_pages,
    )?;
    press_item(&b, "fuxx.back")?;
    settle(&b, ex, |s| !s.loading && s.url == home).await?;
    b.refresh_bar();
    let went_back = buttons_now(&b);
    check(
        went_back == (false, true, "Reload".into()),
        "after back",
        &went_back,
    )?;
    press_item(&b, "fuxx.forward")?;
    settle(&b, ex, |s| !s.loading && s.url == x).await?;

    // A refused address loads nothing: it stays in the field, red, with why as its tooltip.
    type_in_field(&b, "javascript:alert(1)", sel!(insertNewline:))?;
    let field = b.bar.field();
    let refused = json!({
        "url": b.state().url,
        "text": field.stringValue().to_string(),
        "tooltip": field.toolTip().map(|t| t.to_string()),
        "still_typing": field.currentEditor().is_some(),
    });
    check(
        refused["url"] == json!(x)
            && refused["still_typing"] == json!(true)
            && refused["tooltip"]
                .as_str()
                .is_some_and(|t| t.contains("http")),
        "a javascript: address is refused",
        &refused,
    )?;
    // Escape puts the page's address back and gives the page the keyboard.
    type_in_field(&b, "half-typed", sel!(cancelOperation:))?;
    let escaped = (
        field.stringValue().to_string(),
        field.toolTip().is_none(),
        page_has_keyboard(&b),
    );
    check(escaped == (x.clone(), true, true), "Escape", &escaped)?;

    // ⌘L: the field takes the keyboard with all of it selected.
    let cmd_l = window.performKeyEquivalent(&*command_key(window, "l")?);
    let selected = field.currentEditor().map(|e| e.selectedRange());
    check(
        cmd_l && selected.is_some_and(|r| r.location == 0 && r.length == x.chars().count()),
        "⌘L focuses the field",
        &(cmd_l, selected),
    )?;
    // The font-size keys are still swallowed with the field focused.
    let font_in_field = window.performKeyEquivalent(&*command_key(window, "=")?);
    check(font_in_field, "⌘= in the field is swallowed", &())?;
    type_in_field(&b, "", sel!(cancelOperation:))?;

    // The page's light or dark follows macOS, not the fuxx theme (only the bar does): pages
    // and agents see what they saw before the bar.
    let system_dark = system_is_dark(mtm);
    let mut page_dark = vec![];
    for look in [&light, &dark] {
        b.set_look(look);
        b.refresh_bar();
        let dark_page = settle_value(
            &b,
            ex,
            "matchMedia('(prefers-color-scheme: dark)').matches",
            |v| *v == json!(system_dark),
        )
        .await?;
        page_dark.push(dark_page);
    }

    // Light and dark follow the fuxx theme.
    let looks = [&dark, &light].map(|look| {
        b.set_look(look);
        window
            .appearance()
            .map(|a| a.name().to_string())
            .unwrap_or_default()
    });
    check(
        looks == ["NSAppearanceNameDarkAqua", "NSAppearanceNameAqua"],
        "light and dark",
        &looks,
    )?;
    let dir = std::env::temp_dir().join("fuxx-browser-probe");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut pictures = vec![];
    for (name, look) in [("bar-dark.png", &dark), ("bar-light.png", &light)] {
        b.set_look(look);
        let path = dir.join(name);
        std::fs::write(&path, window_png(window)?)
            .map_err(|e| format!("couldn't save {}: {e}", path.display()))?;
        pictures.push(path.display().to_string());
    }

    // The address field off: the buttons stay, the title shows, ⌘L isn't the window's.
    let off = BarLook {
        address_bar: false,
        ..dark
    };
    b.set_look(&off);
    let items_off = bar_items(&b);
    let title_shown = window.titleVisibility() == NSWindowTitleVisibility::Visible;
    // ⌘L goes on to the page (WebKit takes ⌘ keys for the page first), not to the field.
    window.performKeyEquivalent(&*command_key(window, "l")?);
    let cmd_l_off = field.currentEditor().is_some();
    check(
        items_off == ["fuxx.back", "fuxx.forward", "fuxx.reload", "fuxx.mark"]
            && title_shown
            && !cmd_l_off
            && page_has_keyboard(&b),
        "the address field off",
        &(&items_off, title_shown, cmd_l_off),
    )?;
    let path = dir.join("bar-off.png");
    std::fs::write(&path, window_png(window)?)
        .map_err(|e| format!("couldn't save {}: {e}", path.display()))?;
    pictures.push(path.display().to_string());
    b.set_look(&dark);
    let items_on = bar_items(&b);
    check(items_on == items, "the address field back", &items_on)?;
    // ⌘W still closes the window with the bar there.
    let closed = window.performKeyEquivalent(&*command_key(window, "w")?);
    check(closed && b.is_closed(), "⌘W with the bar", &closed)?;
    b.close();

    Ok(json!({
        "items": items,
        "mark": mark,
        "compact": compact,
        "title_hidden": title_hidden,
        "fresh_buttons": fresh,
        "enter": { "url": entered.url, "right_after": after_enter, "field": field_after },
        "after_two_pages": two_pages,
        "after_back": went_back,
        "refused": refused,
        "escape": escaped,
        "cmd_l": { "handled": cmd_l, "selected": selected.map(|r| [r.location, r.length]) },
        "font_key_in_field": font_in_field,
        "appearance": looks,
        "page_follows_macos": { "system_dark": system_dark, "page_dark_with_light_then_dark_bar": page_dark },
        "field_in_bar_after_palette_copies": field_in_bar,
        "hidden_window_can_be_seen": seen,
        "address_bar_off": { "items": items_off, "title_shown": title_shown, "cmd_l_focuses": cmd_l_off },
        "address_bar_on_again": items_on,
        "cmd_w": closed,
        "pictures": pictures,
    }))
}

/// Ask `b`'s toolbar delegate for copies of a button and the field that won't be put in the
/// bar (`willBeInsertedIntoToolbar:` NO).
pub(super) fn palette_copies(b: &Browser) -> Result<(), String> {
    let toolbar = b.window.toolbar().ok_or("no toolbar")?;
    let delegate = toolbar.delegate().ok_or("no toolbar delegate")?;
    for id in ["fuxx.back", "fuxx.address", "fuxx.mark"] {
        // SAFETY: main thread; the toolbar delegate's own method, with its argument types.
        let _: Option<Retained<NSToolbarItem>> = unsafe {
            msg_send![
                &*delegate,
                toolbar: &*toolbar,
                itemForItemIdentifier: &*NSString::from_str(id),
                willBeInsertedIntoToolbar: false
            ]
        };
    }
    Ok(())
}

/// The bar's mark: whether it can be clicked (an action), has a bezel or takes a dropped picture
/// (editable), its picture's size in points, and where a PNG of that picture (at 2×) was saved.
pub(super) fn mark_of(b: &Browser) -> Result<Value, String> {
    let item = bar_item(b, "fuxx.mark")?;
    let view = item.view().ok_or("the mark has no view")?;
    let image_view = view
        .downcast::<NSImageView>()
        .map_err(|_| "the mark isn't a picture")?;
    let image = image_view.image().ok_or("the mark has no picture")?;
    let size = image.size();
    let path = std::env::temp_dir()
        .join("fuxx-browser-probe")
        .join("mark@2x.png");
    std::fs::create_dir_all(path.parent().unwrap_or(&path)).map_err(|e| e.to_string())?;
    std::fs::write(&path, image_png_2x(&image)?)
        .map_err(|e| format!("couldn't save {}: {e}", path.display()))?;
    Ok(json!({
        "clickable": item.action().is_some() || image_view.isEnabled() && image_view.action().is_some(),
        "bordered": item.isBordered(),
        "editable": image_view.isEditable(),
        "size": [size.width, size.height],
        "png": path.display().to_string(),
    }))
}

/// A PNG of `image` drawn at twice its size in points, as on a Retina screen.
pub(super) fn image_png_2x(image: &NSImage) -> Result<Vec<u8>, String> {
    let size = image.size();
    let (width, height) = ((size.width * 2.0) as isize, (size.height * 2.0) as isize);
    // SAFETY: a null planes pointer makes the bitmap allocate its own pixels; 8-bit RGBA with
    // the row and pixel sizes worked out by AppKit (0).
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            width,
            height,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }
    .ok_or("no bitmap for the mark")?;
    // Points over the bitmap's pixels: 2 pixels a point.
    bitmap.setSize(size);
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)
        .ok_or("no drawing context for the mark")?;
    let previous = NSGraphicsContext::currentContext();
    NSGraphicsContext::setCurrentContext(Some(&context));
    image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), size));
    context.flushGraphics();
    NSGraphicsContext::setCurrentContext(previous.as_deref());
    // SAFETY: an empty properties dictionary is valid for every file type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or("the mark couldn't be encoded as PNG")?;
    Ok(png.to_vec())
}

/// Whether macOS is in dark mode, from its own setting (not from fuxx's code).
pub(super) fn system_is_dark(_mtm: MainThreadMarker) -> bool {
    let style = NSUserDefaults::standardUserDefaults()
        .stringForKey(&NSString::from_str("AppleInterfaceStyle"));
    style.is_some_and(|s| s.to_string() == "Dark")
}

/// A built-in theme by name, as `theme = <name>` gives it.
pub(super) fn theme_named(name: &str) -> Theme {
    theme::resolve(&settings::parse(&format!("theme = {name}")), true, &|n| {
        theme::builtin_theme(n).map(str::to_string)
    })
}

/// The identifiers of the items in `b`'s bar, in order.
pub(super) fn bar_items(b: &Browser) -> Vec<String> {
    b.window
        .toolbar()
        .map(|t| {
            t.items()
                .iter()
                .map(|i| i.itemIdentifier().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// The bar's item `identifier`.
pub(super) fn bar_item(b: &Browser, identifier: &str) -> Result<Retained<NSToolbarItem>, String> {
    b.window
        .toolbar()
        .and_then(|t| {
            t.items()
                .iter()
                .find(|i| i.itemIdentifier().to_string() == identifier)
        })
        .ok_or_else(|| format!("no {identifier} in the bar"))
}

/// Back enabled, forward enabled, the reload button's label.
pub(super) fn buttons_now(b: &Browser) -> (bool, bool, String) {
    let enabled = |id| bar_item(b, id).is_ok_and(|i| i.isEnabled());
    let reload = bar_item(b, "fuxx.reload").map_or_else(|e| e, |i| i.label().to_string());
    (enabled("fuxx.back"), enabled("fuxx.forward"), reload)
}

/// Click the bar's button `identifier`, as AppKit does: its action to its target.
pub(super) fn press_item(b: &Browser, identifier: &str) -> Result<(), String> {
    let item = bar_item(b, identifier)?;
    let app = NSApplication::sharedApplication(MainThreadMarker::from(&*b.window));
    // SAFETY: main thread; the item's own action and target, with the item as the sender.
    let sent = unsafe {
        app.sendAction_to_from(
            item.action().ok_or("no action")?,
            item.target().as_deref(),
            Some(&item),
        )
    };
    check(sent, "the button's action was sent", &identifier)
}

/// Type `text` into the address field (it takes the keyboard first), then the key whose
/// command is `command` (`insertNewline:` for Enter, `cancelOperation:` for Escape).
pub(super) fn type_in_field(b: &Browser, text: &str, command: Sel) -> Result<(), String> {
    let field = b.bar.field();
    if field.currentEditor().is_none() {
        b.window.makeFirstResponder(Some(field));
    }
    let editor = field
        .currentEditor()
        .ok_or("the field didn't take the keyboard")?;
    editor.setString(&NSString::from_str(text));
    // SAFETY: main thread; the field editor runs the command as a key would.
    let _: () = unsafe { msg_send![&*editor, doCommandBySelector: command] };
    Ok(())
}

/// Whether the page (not the address field) has the keyboard.
pub(super) fn page_has_keyboard(b: &Browser) -> bool {
    let page: &NSResponder = &b.page.view;
    b.window
        .firstResponder()
        .is_some_and(|r| std::ptr::eq(&*r, page))
}

/// A PNG of the whole window, title bar and all, as it would draw on screen.
pub(super) fn window_png(window: &NSWindow) -> Result<Vec<u8>, String> {
    // SAFETY: main thread; the content view's parent is the window's frame view, which draws
    // the title bar and toolbar.
    let frame_view = unsafe { window.contentView().and_then(|v| v.superview()) }
        .ok_or("the window has no frame view")?;
    let bounds = frame_view.bounds();
    frame_view.layoutSubtreeIfNeeded();
    let bitmap = frame_view
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .ok_or("no bitmap for the window")?;
    frame_view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    // SAFETY: an empty properties dictionary is valid for every file type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or("the window couldn't be encoded as PNG")?;
    Ok(png.to_vec())
}

/// A ⌘-`key` key-down event for `window`.
pub(super) fn command_key(window: &NSWindow, key: &str) -> Result<Retained<NSEvent>, String> {
    let key = NSString::from_str(key);
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::KeyDown,
        NSPoint::new(0.0, 0.0),
        NSEventModifierFlags::Command,
        0.0,
        window.windowNumber(),
        None,
        &key,
        &key,
        false,
        0,
    )
    .ok_or_else(|| "no key event".to_string())
}
