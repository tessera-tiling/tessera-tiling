// SPDX-License-Identifier: GPL-3.0-or-later
//! The descriptors of the Shortcuts page.

use tessera_i18n::Localizer;

use crate::preferences::sections::{ShortcutSubject, describe_shortcuts};

use super::super::{ControlGroup, ControlKind, PreferencesDraft, SectionControlDescriptor};

impl PreferencesDraft {
    /// The Shortcuts page: one row per action, in the group of its subject.
    pub(in crate::view_model) fn shortcut_controls(
        &self,
        localizer: &Localizer,
    ) -> Vec<SectionControlDescriptor> {
        let prefs = &self.model.preferences;
        let hint = localizer.text("ui-shortcuts-hint");
        let disabled_text = localizer.text("ui-shortcut-disabled");
        let described = describe_shortcuts(localizer);
        ShortcutSubject::ORDER
            .into_iter()
            .flat_map(|subject| {
                let group = ControlGroup {
                    id: subject.title_id(),
                    title: subject.title_id().text(localizer),
                };
                described
                    .iter()
                    .filter(move |desc| ShortcutSubject::of(desc.action) == subject)
                    .map(|desc| {
                        let configured = prefs
                            .shortcuts
                            .rows
                            .iter()
                            .find(|r| r.action == desc.action)
                            .map(|r| r.accelerator.as_str())
                            .unwrap_or(desc.accelerator.as_str());
                        let value = if configured.trim().is_empty() {
                            disabled_text.clone()
                        } else {
                            configured.to_owned()
                        };

                        SectionControlDescriptor {
                            id: desc.key.clone(),
                            kind: ControlKind::TextEntry,
                            enabled: true,
                            disabled_reason: None,
                            // The command's name comes from the shortcut table, not the control catalog.
                            label_id: None,
                            label: desc.label.clone(),
                            description_id: Some(tessera_i18n::ids::UI_SHORTCUTS_HINT),
                            description_args: Vec::new(),
                            description: hint.clone(),
                            value,
                            group: None,
                            diagram: None,
                            unit_message: None,
                            options: Vec::new(),
                            choices: Vec::new(),
                            chosen: None,
                        }
                        .in_group(&group)
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}
