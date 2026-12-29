use objc2_app_kit::{NSAlertSecondButtonReturn, NSModalResponseStop};

use super::*;

#[test]
fn each_button_is_its_answer() {
    let typed = || Some("Ada".to_string());
    assert_eq!(
        reply_of(NSAlertFirstButtonReturn, typed()),
        Reply::Accept(typed())
    );
    assert_eq!(reply_of(NSAlertSecondButtonReturn, typed()), Reply::Dismiss);
    assert_eq!(reply_of(NSAlertThirdButtonReturn, None), Reply::Stop);
    assert_eq!(reply_of(NSModalResponseStop, typed()), Reply::Dismiss);
}
