use super::*;
use gpui::{AppContext, TestAppContext};

#[derive(Default)]
struct Host(Vec<String>);

struct Opened(u32);
struct Closed;

#[test]
fn listeners_run_at_once_in_order() {
    let bus = EventBus::<Host>::new()
        .on::<Opened>(|host, e, _| host.0.push(format!("first {}", e.0)))
        .on::<Opened>(|host, e, _| host.0.push(format!("second {}", e.0)));
    let cx = TestAppContext::single();
    let host = cx.update(|cx| cx.new(|_| Host::default()));
    cx.update(|cx| {
        host.update(cx, |host, cx| {
            bus.tell(host, &Opened(7), cx);
            assert_eq!(host.0, ["first 7", "second 7"], "before `tell` returns");
        })
    });
}

#[test]
fn a_fact_reaches_only_its_own_listeners() {
    let bus = EventBus::<Host>::new()
        .on::<Opened>(|host, _, _| host.0.push("opened".into()))
        .on::<Closed>(|host, _, _| host.0.push("closed".into()));
    let cx = TestAppContext::single();
    let host = cx.update(|cx| cx.new(|_| Host::default()));
    cx.update(|cx| {
        host.update(cx, |host, cx| {
            bus.tell(host, &Closed, cx);
            assert_eq!(host.0, ["closed"]);
            bus.tell(host, &"nobody listens", cx);
            assert_eq!(host.0, ["closed"]);
        })
    });
}
