//! A tab's view with its type erased, as the shell holds it; a kind gets its own view back with `downcast`. Must not:
//! read a kind's state for the chrome (the registry's facts do that, from the host).

use std::any::Any;

use gpui::{AnyView, App, Entity, EntityId, FocusHandle};

use super::{Close, RenderPolicy, TabItem};

/// Any tab kind's view.
pub trait TabHandle {
    fn kind(&self) -> &'static str;
    fn entity_id(&self) -> EntityId;
    fn view(&self) -> AnyView;
    fn focus_handle(&self, cx: &App) -> FocusHandle;
    fn render_policy(&self, cx: &App) -> RenderPolicy;
    fn behind(&self, cx: &App) -> Option<AnyView>;
    /// Asks the view what closing it leaves (`TabItem::on_close`).
    fn close(&self, cx: &mut App) -> Close;
    /// Tells the view the person chose its tab (`TabItem::on_shown`).
    fn shown(&self, cx: &mut App);
    fn boxed_clone(&self) -> Box<dyn TabHandle>;
    fn as_any(&self) -> &dyn Any;
}

impl<T: TabItem> TabHandle for Entity<T> {
    fn kind(&self) -> &'static str {
        T::KIND
    }

    fn entity_id(&self) -> EntityId {
        Entity::entity_id(self)
    }

    fn view(&self) -> AnyView {
        self.clone().into()
    }

    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.read(cx).focus_handle(cx)
    }

    fn render_policy(&self, cx: &App) -> RenderPolicy {
        self.read(cx).render_policy()
    }

    fn behind(&self, cx: &App) -> Option<AnyView> {
        self.read(cx).behind(cx)
    }

    fn close(&self, cx: &mut App) -> Close {
        self.update(cx, |view, cx| view.on_close(cx))
    }

    fn shown(&self, cx: &mut App) {
        self.update(cx, |view, cx| view.on_shown(cx));
    }

    fn boxed_clone(&self) -> Box<dyn TabHandle> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `handle`'s view as its kind's own type, if it is that kind.
pub fn downcast<T: TabItem>(handle: &dyn TabHandle) -> Option<&Entity<T>> {
    handle.as_any().downcast_ref::<Entity<T>>()
}
