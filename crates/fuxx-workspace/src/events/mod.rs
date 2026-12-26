//! Facts told to the features that care (Arch 3d): whoever sees something happen tells it once, and each listener, a
//! plain function of the host's, does its own part. One list, written in one place, so what happens and in what order
//! is read there. Must not: name a fact or the host (the app's), keep a fact for later, or run anything off the call.
//!
//! A listener may tell another kind of fact, never its own kind: that would not end.

use std::any::{Any, TypeId};

use gpui::Context;

/// What a listener for facts of kind `E` is.
pub type Listener<H, E> = fn(&mut H, &E, &mut Context<H>);

/// Who hears of what, in the order they were added.
pub struct EventBus<H> {
    listeners: Vec<(TypeId, Box<dyn Any>)>,
    host: std::marker::PhantomData<fn(&mut H)>,
}

impl<H: 'static> Default for EventBus<H> {
    fn default() -> Self {
        Self::new()
    }
}

impl<H: 'static> EventBus<H> {
    pub fn new() -> Self {
        Self {
            listeners: Vec::new(),
            host: std::marker::PhantomData,
        }
    }

    /// `listener` hears each `E` from now on, after those added before it.
    pub fn on<E: 'static>(mut self, listener: Listener<H, E>) -> Self {
        self.listeners.push((TypeId::of::<E>(), Box::new(listener)));
        self
    }

    /// Every listener for `E` runs, now and in order.
    pub fn tell<E: 'static>(&self, host: &mut H, event: &E, cx: &mut Context<H>) {
        let heard = self
            .listeners
            .iter()
            .filter(|(kind, _)| *kind == TypeId::of::<E>());
        for listener in heard.filter_map(|(_, l)| l.downcast_ref::<Listener<H, E>>()) {
            listener(host, event, cx);
        }
    }
}

#[cfg(test)]
mod tests;
