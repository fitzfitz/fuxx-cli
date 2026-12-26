//! The Plugins page's number fields: one per number setting of an installed plugin (M11au).

use gpui::{Context, Subscription, Window, prelude::*};

use super::PreferencesView;
use crate::plugins;
use crate::plugins::PluginSettings;
use crate::preferences_plugins;
use fuxx_plugins::settings as plugin_settings;
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};

/// One plugin number setting's field and what saves it.
pub(super) struct PluginField {
    plugin: String,
    name: String,
    pub(super) input: gpui::Entity<NameInput>,
    /// The text the page last put in the field: leaving it unchanged saves nothing.
    shown: String,
    _save: Subscription,
}

impl PreferencesView {
    /// The field of plugin `plugin`'s number setting `name`, once the page has made it.
    pub(crate) fn plugin_field(&self, plugin: &str, name: &str) -> Option<gpui::Entity<NameInput>> {
        self.plugin_fields
            .iter()
            .find(|f| f.plugin == plugin && f.name == name)
            .map(|f| f.input.clone())
    }

    /// Make a field for each installed plugin's number setting that has none, and drop the fields
    /// of settings that are gone. A field the user isn't in takes a kept value that changed (a
    /// plugin update can move a default). Enter, or leaving a field whose text the user changed,
    /// keeps a new number; anything else (and Escape) puts the kept value back.
    pub(super) fn sync_plugin_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted: Vec<(String, plugin_settings::Setting)> = cx
            .try_global::<plugins::Plugins>()
            .map(|p| {
                p.records
                    .iter()
                    .flat_map(|r| {
                        r.settings
                            .iter()
                            .filter(|s| s.kind == plugin_settings::Kind::Number)
                            .map(|s| (r.id.clone(), s.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.plugin_fields.retain(|f| {
            wanted
                .iter()
                .any(|(plugin, s)| *plugin == f.plugin && s.name == f.name)
        });
        for (plugin, setting) in wanted {
            let now =
                plugin_settings::current(&cx.global::<PluginSettings>().values, &plugin, &setting);
            if let Some(field) = self
                .plugin_fields
                .iter_mut()
                .find(|f| f.plugin == plugin && f.name == setting.name)
            {
                let focused =
                    gpui::Focusable::focus_handle(field.input.read(cx), cx).is_focused(window);
                if let Some(text) = preferences_plugins::field_refresh(&field.shown, &now, focused)
                {
                    field.input.update(cx, |input, cx| {
                        input.set_text(text.clone());
                        cx.notify();
                    });
                    field.shown = text;
                }
                continue;
            }
            let input = cx.new(|cx| NameInput::new(now.clone(), window, cx));
            let (id, name) = (plugin.clone(), setting.name.clone());
            let save = cx.subscribe_in(&input, window, move |this, input, event, window, cx| {
                // The setting as installed now, not as it was when the field was made.
                let Some(s) = plugins::declared_setting(cx, &id, &name) else {
                    return;
                };
                let kept = plugin_settings::current(&cx.global::<PluginSettings>().values, &id, &s);
                let Some(field) = this
                    .plugin_fields
                    .iter_mut()
                    .find(|f| f.plugin == id && f.name == name)
                else {
                    return;
                };
                let edit = match event {
                    NameInputEvent::Confirm(text) => preferences_plugins::number_edit(text, &kept),
                    // Escape (the box still has focus): back to what was kept.
                    NameInputEvent::Cancel
                        if gpui::Focusable::focus_handle(input.read(cx), cx).is_focused(window) =>
                    {
                        preferences_plugins::NumberEdit::Revert
                    }
                    // Left: as Enter, if the user typed anything.
                    NameInputEvent::Cancel => {
                        preferences_plugins::number_left(input.read(cx).text(), &field.shown, &kept)
                    }
                };
                match edit {
                    preferences_plugins::NumberEdit::Save(value) => {
                        field.shown = value.clone();
                        plugins::set_setting(&id, &s, &value, cx)
                    }
                    _ => {
                        field.shown = kept.clone();
                        input.update(cx, |input, cx| {
                            input.set_text(kept);
                            cx.notify();
                        })
                    }
                }
            });
            self.plugin_fields.push(PluginField {
                plugin,
                name: setting.name,
                input,
                shown: now,
                _save: save,
            });
        }
    }
}
