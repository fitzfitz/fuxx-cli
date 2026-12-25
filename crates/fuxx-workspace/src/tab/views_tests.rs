use fuxx_base::ids::TabId;
use gpui::{AppContext, TestAppContext};

use super::fake_tests::FakeView;
use super::{RenderPolicy, TabHandle, TabViews, downcast, render_policy};

fn view(cx: &mut gpui::App, keep: bool) -> Box<dyn TabHandle> {
    let focus = cx.focus_handle();
    Box::new(cx.new(|_| FakeView::new(focus, keep)))
}

#[test]
fn keep_alive_close_holds_the_handle_until_released() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        let mut views = TabViews::default();
        views.insert(TabId(1), view(cx, true));
        views.insert(TabId(2), view(cx, false));
        views.close(TabId(1));
        views.sweep(|tab| tab != TabId(2));
        assert!(views.get(TabId(1)).is_none() && views.get(TabId(2)).is_none());
        assert!(
            views.release_kept("fake").is_empty(),
            "nothing kept before settling"
        );
        views.settle(cx);
        let kept = views.release_kept("fake");
        assert_eq!(kept.len(), 1, "only the keep-alive view is held");
        assert!(views.release_kept("fake").is_empty());
    });
}

#[test]
fn a_handle_gives_back_its_view() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        let handle = view(cx, false);
        assert_eq!(handle.kind(), "fake");
        let entity = downcast::<FakeView>(handle.as_ref()).expect("its own type");
        assert!(!entity.read(cx).closed);
        handle.close(cx);
        assert!(entity.read(cx).closed);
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
