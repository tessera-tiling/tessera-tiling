// SPDX-License-Identifier: GPL-3.0-or-later
//! The descriptors of the Mouse page.

use crate::preferences::BackendFacts;
use crate::preferences::edit::ControlId;
use crate::preferences::sections::{
    MouseControlAvailability, UNREACHABLE_REASON_ID, describe_mouse_controls_for,
};
use crate::view_model::{ControlGroup, ControlKind, PreferencesDraft, SectionControlDescriptor};
use tessera_i18n::Localizer;

impl PreferencesDraft {
    /// The Mouse page: every option of the shared list, one row
    /// each, with the reason beside a control this session cannot back.
    pub(in crate::view_model) fn mouse_controls(
        &self,
        localizer: &Localizer,
    ) -> Vec<SectionControlDescriptor> {
        let mouse = &self.model.preferences.mouse;
        let reason = if self.model.preferences.debug.integration.is_some() {
            tessera_i18n::ids::UI_CONTROL_UNAVAILABLE_INTEGRATION
        } else {
            UNREACHABLE_REASON_ID
        };
        let reachable = self.model.preferences.debug.window_manager_reachable();
        // The descriptors of the shared Mouse list; a control the backend has not proven stays
        // listed, disabled, and says why next to it.
        let mut controls: Vec<SectionControlDescriptor> =
            describe_mouse_controls_for(localizer, reachable)
                .into_iter()
                .flat_map(|group| {
                    let heading = ControlGroup {
                        id: match group.group_id.as_str() {
                            "mouse.focus" => tessera_i18n::ids::UI_SECTION_MOUSE_FOCUS,
                            _ => tessera_i18n::ids::UI_SECTION_MOUSE_MOVEMENT,
                        },
                        title: group.title,
                    };
                    group.controls.into_iter().map(move |control| {
                        // The preference behind each toggle follows its stable control id.
                        // The pinned mouse test names every key this page backs.
                        let value = match control.key {
                            ControlId::PointerWarp => mouse.mouse_follows_focus,
                            ControlId::FocusFollowsMouse => mouse.focus_follows_mouse,
                            ControlId::MouseSwapsWindows => mouse.mouse_swaps_windows,
                            _ => mouse.mouse_resizes_windows,
                        };
                        let id = control.key.id().to_owned();
                        let mut row = SectionControlDescriptor::catalog(
                            localizer,
                            &id,
                            ControlKind::Toggle,
                            matches!(control.availability, MouseControlAvailability::Available),
                            (control.label_id, control.tooltip_id),
                            value.to_string(),
                        )
                        .with_diagram(control.diagram)
                        .in_group(&heading);
                        if !control.unavailable_reason.is_empty() {
                            row.description = reason.text(localizer);
                            row.description_id = Some(reason);
                            row.disabled_reason = row.description_text().filter(|_| !row.enabled);
                        }
                        row
                    })
                })
                .collect();
        if self
            .model
            .preferences
            .debug
            .backend
            .as_ref()
            .is_some_and(BackendFacts::has_native_drag_tiling)
        {
            const ID: tessera_i18n::Message = tessera_i18n::ids::UI_MOUSE_NATIVE_TILING_WARNING;
            // The warning leads the page, above the first group (`banner('warn', ...)`).
            controls.insert(
                0,
                SectionControlDescriptor::note(
                    "mouse.native-tiling-warning",
                    Some(ID),
                    ID.text(localizer),
                ),
            );
        }
        controls
    }
}
