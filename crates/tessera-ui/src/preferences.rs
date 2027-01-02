// SPDX-License-Identifier: GPL-3.0-or-later
//! Preference data, validation, and application-action mapping.
//!
//! This module is toolkit-free so it can be tested without a display: the
//! composition root converts `Settings` into a [`PreferencesModel`], the
//! window of the selected UI provider emits [`PreferencesChange`] values back,
//! and the model reads configuration without depending on X11 or the backend.
//! The window itself lives in the provider crates.
//!
//! Every user-visible string is looked up in `tessera-i18n`. Invalid input is
//! rejected inline with a localized message and is never emitted as a change,
//! so a malformed value cannot silently reach the configuration layer.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WelcomePress {
    Arrange,
    NotNow,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Welcome {
    pub start_at_login: Option<bool>,
    pub can_arrange: bool,
    pub needs_permission: bool,
}

pub mod capture;
pub mod change_port;
pub mod diagram;
pub mod edit;
pub mod navigation;
pub mod offscreen;
pub mod page_composition;
pub mod pages;
pub mod problems;
pub mod remote;
pub mod rule_form;
pub mod sections;
pub mod window_actions;
pub mod window_chrome;
pub mod window_controller;
pub mod window_session;
pub mod wire;

mod change;
mod commands;
mod debug;
mod fitting;
pub use fitting::{CaptionButtonRoles, FittedHeight};
pub(crate) mod labels;
mod layout_cycle;
mod model;
pub(crate) mod updates;
pub use updates::{Updates, VersionAnswer};
mod pane_general;
mod panes;
mod parse;
mod preview_model;
mod session_change;
mod session_facts;
pub(crate) mod shortcuts;

/// Width of the preferences window in logical px: 1120, capped to the work area on a narrower screen.
pub(crate) const WINDOW_WIDTH: u32 = 1120;
/// Height the preferences window opens at.
pub(crate) const WINDOW_HEIGHT: u32 = 780;
/// Smallest height the user may shrink the window to; the height stays free.
pub(crate) const WINDOW_MIN_HEIGHT: u32 = 560;
/// Window width at or below which the preferences use the compact form (no
/// sidebar, wrapped row controls): the single breakpoint,
/// `@container win (max-width:680px)`. Reached only when the work area caps
/// the width below [`WINDOW_WIDTH`].
pub(crate) const COMPACT_WIDTH: u32 = 680;

/// The width at or under which the window is tight: below the compact breakpoint, where a
/// narrow phone-sized window drops what the compact form still kept (480 px).
pub(crate) const TIGHT_WIDTH: u32 = 480;

/// The narrowest width a window must fit in, in every locale: the compact form at its least.
pub(crate) const NARROW_WIDTH: u32 = 400;

/// Width of the preferences window on a work area `available` px wide: the width of
/// [`WindowSpec::fit`](crate::toolkit::layout::WindowSpec::fit).
pub fn window_width(available: u32) -> u32 {
    use crate::toolkit::layout::{Size, WindowSpec};
    WindowSpec::PREFERENCES
        .fit(Size {
            width: available,
            height: WINDOW_HEIGHT,
        })
        .width
}

/// Window policy for the preferences window: fixed-width vertical resize,
/// never maximizable or fullscreenable, keeping its declared proportions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreferencesWindowPolicy {
    pub maximizable: bool,
    pub fullscreenable: bool,
    pub resize: crate::toolkit::layout::Resize,
    pub fixed_width: u32,
}

impl PreferencesWindowPolicy {
    /// Canonical policy derived from [`WindowSpec::PREFERENCES`].
    pub fn for_work_area(work_area: crate::toolkit::layout::Size) -> Self {
        let spec = crate::toolkit::layout::WindowSpec::PREFERENCES;
        Self {
            maximizable: spec.maximizable(),
            fullscreenable: spec.fullscreenable(),
            resize: spec.resize(),
            fixed_width: spec.fit(work_area).width,
        }
    }
}
/// Rounded mean of the four screen-edge margins.
pub(crate) fn mean_margin(margins: Margins) -> u32 {
    let sum = u64::from(margins.top)
        + u64::from(margins.right)
        + u64::from(margins.bottom)
        + u64::from(margins.left);
    ((sum + 2) / 4) as u32
}

pub use crate::hud::HUD_TIMEOUT;
pub use crate::view_model::pages::areas::text;
pub use crate::view_model::pages::areas::{
    AreaCard, AreaFilter, AreaGroup, AreaInitial, AreaInitials, AreaMoveOutcome, AreaWindow,
    AreasState, BoardTexts, CardTexts, MoveStep, destination_unavailable, empty_list_hint,
    empty_list_text, group_title, heading_text, initial_card, layout_options, monitor_alternative,
    monitor_resolution, monitor_resolution_text, session_description_id,
};
pub use crate::view_model::pages::rules::{
    ClickPickOutcome, FloatCause, HeldEntry, MoveOffer, OpenWindowRow, OpenWindows, OrderArrow,
    PickStartError, PlacementState, ReplacePlan, RuleAsk, RuleBehavior, RuleCondition,
    RuleEditorPlan, RuleEffect, RuleEmpty, RuleGroup, RuleLine, RulePreview, RuleReach, RuleRow,
    RuleRowParts, RuleSource, RuleTester, RuleVerdict, RulesPaneModel, RulesState, Segment,
    VerdictLine, WindowPicker, WindowPlacement, app_display_name,
};
pub use crate::view_model::{
    AboutField, AboutState, DiagnosticsState, HiddenControlsGroup, LICENSE_URL, LayoutGalleryEntry,
    LayoutTable, LayoutTableRow, LayoutsGallery, WarningKind, copyright_line, cycle_toggled,
    layout_table, layout_use_in_text, layout_used_in, layout_used_in_text, license_name,
    license_text, no_main_pane_note, split_sentence, third_party_licenses_file,
};
pub use change::{
    ChangeFailure, PreferencesChange, SwapAnswer, action_names, action_request, is_command_action,
    preference_control_id,
};
pub use commands::{
    COMMAND_IDS, CommandEntry, PARAMETERIZED_COMMAND_IDS, ShortcutAction, ShortcutActionExt,
    command_entries, command_label, command_message_id, message_ids,
};
pub use debug::{
    BackendFacts, CapabilityState, DebugRuntimeFacts, DiagnosticRow, DiagnosticSummary,
    DivergenceRow, HiddenControlRow, NATIVE_DRAG_TILING, REPORT_LOCALE_PREFIX,
    REPORT_TILING_ENABLED_FIELD, REPORT_WINDOWS_FIELD, RESET_LAYOUTS_DONE_ID,
    ResetLayoutsConfirmation, area_rules_without_effect, debug_short_report, debug_summary,
    diagnostic_snapshot_state, diagnostic_text, divergence_message, divergence_text,
    hidden_controls, layout_preview_slug, rect_code, window_code,
};
pub use labels::{
    LAYOUT_ENTRIES, LayoutEntry, RULES_NEW_ID, layout_description, layout_display_names,
    layout_entry, layout_label, layout_message, monitor_display_name, rule_condition_label,
    rule_effect_label, rule_exception_text, rule_switch_label, scope_output_label,
    workspace_display_name,
};
pub use layout_cycle::{
    CycleAsk, CycleEdit, CycleState, SAMPLE_WINDOWS_DEFAULT, SAMPLE_WINDOWS_MAX, SAMPLE_WINDOWS_MIN,
};
pub use model::{
    ArrangementChoice, ConfigurationFault, LayoutSuggestionRow, Margins, PreferenceTab,
    PreferencesModel, ProgramLicense, RuleFields, ScopeChoice, SwapOfferRow, SwapUndoRow,
    WorkspaceAssignmentRow, WorkspaceLayoutRow,
};
pub use pages::welcome;
pub use pane_general::{
    ApplicationPaneModel, DecorationsSupport, GeneralPaneModel, HudOptions, LengthUnit,
    McpListenerState, McpToolDescriptor, McpToolRow, McpToolSelection, ModifierNames,
    OVERFLOW_POLICY_OPTIONS, ReservedArea, SessionTerms, StatusIconPlace, SystemNotices,
    overflow_policy_option_id,
};
pub use panes::{
    AboutPaneModel, CustomLayoutRow, CustomLayoutStatus, DebugPaneModel, FileWarning,
    FloatingPaneModel, LayoutsPaneModel, MousePaneModel, ShortcutCollisionRow,
    ShortcutRegistration, ShortcutsPaneModel, UnusedReason,
};
pub use parse::{
    FieldError, NumericField, comma_separated, escape_field, floating_rule_fields, key_bounds,
    length_unit_message_on, parse_bounded, parse_numeric, parse_resize_step, parse_rule_list,
    parse_shortcut, split_unescaped, unescape_field, uniform_margins, uniform_padding,
};
pub use preview_model::{
    DesktopFacts, DesktopLimits, WorkspaceLimit, preview_monitors, unavailable_for_desktop,
    workspace_reason, workspace_reason_with, workspace_rows,
};
pub use session_change::{PreferencesRefresh, SessionChange, SessionChanges, preferences_refresh};
pub use session_facts::{DisplayServer, SessionKind, WindowManagerId};
pub use shortcuts::chord;
pub use shortcuts::{
    BASE_GROUP_COUNT, KEY_JOIN, ModifierGroupDescription, ModifierGroupError, ShortcutRow,
    combination_keys, combination_label, default_shortcuts, describe_modifier_groups,
    modifier_group_error, modifier_group_error_text, modifier_label,
};
pub use window_session::WindowSession;
#[cfg(test)]
mod tests {
    use super::{Margins, mean_margin};

    #[test]
    fn mean_margin_rounds_half_up() {
        assert_eq!(
            mean_margin(Margins {
                top: 0,
                right: 0,
                bottom: 0,
                left: 2,
            }),
            1
        );
    }

    #[test]
    fn window_fitting_tracks_areas_clipping_and_oversize_placement() {
        use super::PreferencesWindowPolicy as Fit;
        use crate::toolkit::layout::Size;
        use tessera_core::geometry::Rect;

        let first = Size {
            width: 900,
            height: 700,
        };
        let owner = Size {
            width: 640,
            height: 500,
        };
        assert_eq!(Fit::dialog_work_area(Some(owner), || Some(first)), owner);
        assert_eq!(Fit::dialog_work_area(None, || Some(first)), first);
        assert_eq!(
            Fit::dialog_work_area(None, || None),
            Size {
                width: u32::MAX,
                height: u32::MAX
            }
        );
        let rect = |x, y, width, height| Rect::new(x, y, width, height).expect("test rectangle");
        let asked = rect(750, 10, 250, 100);
        assert_eq!(
            Fit::clip_to_monitor(asked, rect(0, 0, 800, 700), || panic!(
                "other monitor queried"
            )),
            None
        );
        assert_eq!(
            Fit::clip_to_monitor(asked, rect(800, 0, 800, 700), || Some(rect(
                800, 40, 800, 660
            ))),
            Some(rect(800, 40, 200, 70))
        );
        assert_eq!(Fit::inward((49, 1400), (0, 1268)), -49);
        assert_eq!(Fit::inward((100, 900), (0, 1268)), 0);

        assert!(Fit::retry_work_area(true, true));
        assert!(!Fit::retry_work_area(false, true));
        assert!(!Fit::retry_work_area(true, false));
        assert!(!Fit::needs_refit(400.0, 400.49));
        assert!(Fit::needs_refit(400.0, 400.5));
        assert!(Fit::needs_refit(400.0, 399.5));
        assert!(!Fit::overflows(400.5, 400.0));
        assert!(Fit::overflows(400.51, 400.0));

        let reports = [400.0, 400.25, 400.75, 400.5, 500.0];
        let refits = reports
            .windows(2)
            .filter(|pair| Fit::needs_refit(pair[0], pair[1]))
            .count();
        assert_eq!(refits, 2);
    }
}
pub mod mcp_levels;
