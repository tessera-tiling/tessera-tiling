// SPDX-License-Identifier: GPL-3.0-or-later
//! The mouse controls the Mouse section lists and whether the backend proves each one.

use tessera_i18n::Localizer;
use tessera_i18n::Message;

use crate::preferences::diagram::RowDiagram;
use crate::preferences::edit::ControlId;

/// The catalog id of why the mouse controls cannot be changed without a reachable window manager.
pub const UNREACHABLE_REASON_ID: tessera_i18n::Message =
    tessera_i18n::ids::UI_CONTROL_UNAVAILABLE_UNREACHABLE;

/// Whether the backend proves the effect of a mouse control.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MouseControlAvailability {
    /// The session applies the change and the effect is verified.
    Available,
    /// The control is visible but disabled, with the reason spelled out.
    Unavailable {
        /// Why the control cannot be changed yet.
        reason: String,
    },
}

/// One mouse control.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MouseControlDescription {
    /// Stable key of the control.
    pub key: ControlId,
    /// Catalog id of the label.
    pub label_id: tessera_i18n::Message,
    /// Catalog id of the explanation.
    pub tooltip_id: Message,
    /// Localized label of the control.
    pub label: String,
    /// Localized explanation of what the control does.
    pub tooltip: String,
    /// Whether the control can be changed.
    pub availability: MouseControlAvailability,
    /// Why the control cannot be changed, empty when it is available.
    pub unavailable_reason: String,
    /// The picture that shows what the control does.
    pub diagram: RowDiagram,
}

/// A group of mouse controls.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MouseControlGroup {
    /// Stable key of the group.
    pub group_id: String,
    /// Localized name of the group.
    pub title: String,
    /// The controls of the group.
    pub controls: Vec<MouseControlDescription>,
}

/// Describes the mouse controls, split into focus and movement, for a session that may not
/// reach its window manager (`reachable == false`): every control is then unavailable, with the
/// reason spelled out.
///
/// Focus and pointer sit apart from movement and resizing, because they
/// answer different questions: one decides which window has the focus, the
/// other decides how a window moves.
pub fn describe_mouse_controls_for(
    localizer: &Localizer,
    reachable: bool,
) -> Vec<MouseControlGroup> {
    let focus = MouseControlGroup {
        group_id: "mouse.focus".to_owned(),
        title: localizer.text("ui-section-mouse-focus"),
        controls: vec![
            MouseControlDescription {
                key: ControlId::PointerWarp,
                label_id: tessera_i18n::ids::UI_LABEL_MOUSE_FOLLOWS_FOCUS,
                tooltip_id: tessera_i18n::ids::UI_TOOLTIP_MOUSE_FOLLOWS_FOCUS,
                label: localizer.text("ui-label-mouse-follows-focus"),
                tooltip: localizer.text("ui-tooltip-mouse-follows-focus"),
                availability: MouseControlAvailability::Available,
                unavailable_reason: String::new(),
                diagram: RowDiagram::PointerFollowsFocus,
            },
            MouseControlDescription {
                key: ControlId::FocusFollowsMouse,
                label_id: tessera_i18n::ids::UI_LABEL_FOCUS_FOLLOWS_MOUSE,
                tooltip_id: tessera_i18n::ids::UI_TOOLTIP_FOCUS_FOLLOWS_MOUSE,
                label: localizer.text("ui-label-focus-follows-mouse"),
                tooltip: localizer.text("ui-tooltip-focus-follows-mouse"),
                availability: MouseControlAvailability::Available,
                unavailable_reason: String::new(),
                diagram: RowDiagram::FocusFollowsPointer,
            },
        ],
    };

    let movement = MouseControlGroup {
        group_id: "mouse.movement".to_owned(),
        title: localizer.text("ui-section-mouse-movement"),
        controls: vec![
            MouseControlDescription {
                key: ControlId::MouseSwapsWindows,
                label_id: tessera_i18n::ids::UI_LABEL_MOUSE_SWAPS_WINDOWS,
                tooltip_id: tessera_i18n::ids::UI_TOOLTIP_MOUSE_SWAPS_WINDOWS,
                label: localizer.text("ui-label-mouse-swaps-windows"),
                tooltip: localizer.text("ui-tooltip-mouse-swaps-windows"),
                availability: MouseControlAvailability::Available,
                unavailable_reason: String::new(),
                diagram: RowDiagram::SwapOnDrag,
            },
            MouseControlDescription {
                key: ControlId::MouseResizesWindows,
                label_id: tessera_i18n::ids::UI_LABEL_MOUSE_RESIZES_WINDOWS,
                tooltip_id: tessera_i18n::ids::UI_TOOLTIP_MOUSE_RESIZES_WINDOWS,
                label: localizer.text("ui-label-mouse-resizes-windows"),
                tooltip: localizer.text("ui-tooltip-mouse-resizes-windows"),
                availability: MouseControlAvailability::Available,
                unavailable_reason: String::new(),
                diagram: RowDiagram::ResizeOnDrag,
            },
        ],
    };

    let mut groups = vec![focus, movement];
    if !reachable {
        // The controls act through the window manager; with none reached they stay visible,
        // disabled, and say what to do, instead of reporting a change they cannot make.
        let reason = UNREACHABLE_REASON_ID.text(localizer);
        for control in groups
            .iter_mut()
            .flat_map(|group| group.controls.iter_mut())
        {
            control.availability = MouseControlAvailability::Unavailable {
                reason: reason.clone(),
            };
            control.unavailable_reason.clone_from(&reason);
        }
    }
    groups
}
