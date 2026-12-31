//! The other programs on fuxx's Chrome (Browser 3): the door they come in by, opened when it is asked for, and the pages
//! they open, told to whoever listens. A page that one of fuxx's own opens goes: its address is opened in that one.
//! Must not: know what is done with another's page.

use std::cell::RefCell;
use std::rc::Rc;

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Value, json};

use fuxx_browser::cdp::DOOR;
use fuxx_browser::cdp::targets::{Targets, Whose};

use super::{Helper, STOPPED};
use crate::answers::Slot;
use crate::answers::answer;
use crate::chromium::Guest;

/// Who is told of others' pages.
pub(in crate::chromium) type Listener = Rc<RefCell<Option<UnboundedSender<Guest>>>>;

#[derive(Default)]
pub(super) struct Others {
    targets: RefCell<Targets>,
    listener: Listener,
    /// Those who wait for the door's address.
    waiting: RefCell<Vec<Slot<String>>>,
}

impl Others {
    pub(super) fn told_to(listener: Listener) -> Self {
        Self {
            listener,
            ..Self::default()
        }
    }
}

impl Helper {
    /// A page of fuxx's own (`Target.createTarget`'s `params`): what it is called.
    pub(in crate::chromium) fn makes_page(
        self: &Rc<Self>,
        params: Value,
        then: impl FnOnce(Result<String, String>) + 'static,
    ) {
        self.others.targets.borrow_mut().asks();
        let this = Rc::downgrade(self);
        self.call(None, "Target.createTarget", params, move |made| {
            let made = made.map(|m| m["targetId"].as_str().unwrap_or_default().to_string());
            if let Some(this) = this.upgrade() {
                let target = made.as_deref().ok();
                let known = this.others.targets.borrow_mut().made(target);
                for whose in known {
                    this.hears_whose(whose);
                }
            }
            then(made);
        });
    }

    /// Whether `target` is another's page, and there.
    pub(in crate::chromium) fn has_guest(&self, target: &str) -> bool {
        self.others.targets.borrow().is_another(target)
    }

    /// Where another program can speak to this Chrome, into `slot`.
    pub(in crate::chromium) fn opens_door(&self, slot: Slot<String>) {
        if self.is_gone() {
            return answer(&slot, Err(STOPPED.to_string()));
        }
        self.others.targets.borrow_mut().lets_others_in();
        self.others.waiting.borrow_mut().push(slot);
        let _ = self.lines.send(DOOR.to_string());
    }

    pub(super) fn door_is(&self, door: &Result<String, String>) {
        let door = (door.clone()).map_err(|why| format!("Chromium's door didn't open: {why}"));
        for slot in self.others.waiting.take() {
            answer(&slot, door.clone());
        }
    }

    pub(super) fn hears_of_a_target(&self, method: &str, params: &Value) {
        let whose = self.others.targets.borrow_mut().hears(method, params);
        if let Some(whose) = whose {
            self.hears_whose(whose);
        }
    }

    fn hears_whose(&self, whose: Whose) {
        let guest = match whose {
            Whose::Popup(target) => {
                let close = json!({ "targetId": target });
                return self.tell(None, "Target.closeTarget", close);
            }
            Whose::Another(target) => Guest::Came(target),
            Whose::Gone(target) => Guest::Went(target),
        };
        if let Some(listener) = &*self.others.listener.borrow() {
            let _ = listener.unbounded_send(guest);
        }
    }

    /// Chrome is gone, and all who were on it.
    pub(super) fn others_end(&self) {
        self.door_is(&Err(STOPPED.to_string()));
        let gone = self.others.targets.borrow_mut().ends();
        for whose in gone {
            self.hears_whose(whose);
        }
    }
}
