use fuxx_base::ids::TabId;
use gpui::{AppContext, TestAppContext};

use super::fake_tests::FakeView;
use super::{RenderPolicy, TabHandle, TabViews, downcast, render_policy};

fn view(cx: &mut gpui::App, keep: bool) -> Box<dyn TabHandle> {
    let focus = cx.focus_handle();
    if keep {
        Box::new(cx.new(|_| FakeView::<true>::new(focus)))
    } else {
        Box::new(cx.new(|_| <FakeView>::new(focus)))
    }
}

/// Closing decides at once, with no frame to wait for: a view whose kind drops it goes now (an agent's process ends with
/// its tab, drawn or not); a kept-alive one is held until its kind releases it.
#[test]
fn keep_alive_close_holds_the_handle_until_released() {
    let cx = TestAppContext::single();
    let (mut views, weak) = cx.update(|cx| {
        let mut views = TabViews::default();
        let dropped = view(cx, false);
        let weak = downcast::<FakeView>(dropped.as_ref())
            .expect("its own type")
            .downgrade();
        views.insert(TabId(1), view(cx, true));
        views.insert(TabId(2), dropped);
        views.close(TabId(1));
        views.sweep(|tab| tab != TabId(2));
        assert!(views.get(TabId(1)).is_none() && views.get(TabId(2)).is_none());
        (views, weak)
    });
    cx.update(|_| {
        assert!(
            weak.upgrade().is_none(),
            "the dropped view is let go at once"
        );
    });
    let kept = views.release_kept("fake");
    assert_eq!(kept.len(), 1, "only the keep-alive view is held");
    assert!(views.release_kept("fake").is_empty());
}
#[test]
fn a_handle_gives_back_its_view() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        let handle = view(cx, false);
        assert_eq!(handle.kind(), "fake");
        assert!(
            downcast::<FakeView>(handle.as_ref()).is_some(),
            "its own type"
        );
        assert!(
            downcast::<FakeView<true>>(handle.as_ref()).is_none(),
            "not another's"
        );
        assert_eq!(handle.on_close(), super::Close::Drop);
    });
}

/// A tab chosen by the person tells its view (an agent lands the keys on a waiting question).
#[test]
fn a_shown_tab_hears_it() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        let handle = view(cx, false);
        let entity = downcast::<FakeView>(handle.as_ref()).expect("its own type");
        assert!(!entity.read(cx).shown);
        handle.shown(cx);
        assert!(entity.read(cx).shown);
    });
}

/// A pane resplit this frame draws its tab live, whatever the kind's own rule (today's terminal rule, for every kind).
#[test]
fn resplit_pane_renders_live() {
    assert_eq!(
        render_policy(RenderPolicy::Cached, true),
        RenderPolicy::Live
    );
    assert_eq!(
        render_policy(RenderPolicy::Cached, false),
        RenderPolicy::Cached
    );
    assert_eq!(render_policy(RenderPolicy::Live, false), RenderPolicy::Live);
}

/// The host seats a view it already has: the tab shows that one from then, and the one it had is let go at once (a
/// terminal whose service came back, an SSH session connected again).
#[test]
fn seating_replaces_a_view_that_changed() {
    let cx = TestAppContext::single();
    let (views, weak, now) = cx.update(|cx| {
        let mut views = TabViews::default();
        let old = view(cx, false);
        let weak = downcast::<FakeView>(old.as_ref())
            .expect("its own type")
            .downgrade();
        assert!(views.seat(TabId(1), old));
        let new = view(cx, false);
        let now = new.entity_id();
        assert!(views.seat(TabId(1), new));
        (views, weak, now)
    });
    cx.update(|_| assert!(weak.upgrade().is_none(), "the old view is let go"));
    assert_eq!(views.get(TabId(1)).map(|v| v.entity_id()), Some(now));
}

#[test]
fn seating_the_same_view_changes_nothing() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        let mut views = TabViews::default();
        let handle = view(cx, false);
        let entity = downcast::<FakeView>(handle.as_ref())
            .expect("its own type")
            .clone();
        assert!(views.seat(TabId(1), handle));
        assert!(!views.seat(TabId(1), Box::new(entity)), "that very view");
        assert_eq!(views.iter().count(), 1);
    });
}

/// A restore reuses tab ids from 0, so it starts with no view at all: one kept under an old id would show in another
/// kind's tab.
#[test]
fn a_cleared_map_holds_no_view() {
    let cx = TestAppContext::single();
    let (views, weak) = cx.update(|cx| {
        let mut views = TabViews::default();
        let handle = view(cx, false);
        let weak = downcast::<FakeView>(handle.as_ref())
            .expect("its own type")
            .downgrade();
        views.insert(TabId(0), handle);
        views.insert(TabId(1), view(cx, false));
        views.clear();
        (views, weak)
    });
    assert_eq!(views.iter().count(), 0);
    cx.update(|_| assert!(weak.upgrade().is_none()));
}

/// A tab about to be drawn hears whether its pane is one of several, and says when that changed its size.
#[test]
fn a_placed_tab_says_when_it_changed() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        let handle = view(cx, false);
        assert!(handle.placed(true, cx));
        assert!(!handle.placed(true, cx), "already so");
    });
}
