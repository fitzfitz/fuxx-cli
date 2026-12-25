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
    /// What closing it leaves (`TabItem::CLOSE`).
    fn on_close(&self) -> Close;
    /// Tells the view the person chose its tab (`TabItem::on_shown`).
    fn shown(&self, cx: &mut App);
    /// Tells the view it is about to be drawn (`TabItem::placed`); true: its size changed.
    fn placed(&self, split: bool, cx: &mut App) -> bool;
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

    fn on_close(&self) -> Close {
        T::CLOSE
    }

    fn shown(&self, cx: &mut App) {
        self.update(cx, |view, cx| view.on_shown(cx));
    }

    fn placed(&self, split: bool, cx: &mut App) -> bool {
        self.update(cx, |view, cx| view.placed(split, cx))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `handle`'s view as its kind's own type, if it is that kind.
pub fn downcast<T: TabItem>(handle: &dyn TabHandle) -> Option<&Entity<T>> {
    handle.as_any().downcast_ref::<Entity<T>>()
}
