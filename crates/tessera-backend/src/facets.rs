// SPDX-License-Identifier: GPL-3.0-or-later
//! Protocol-neutral session inventory and operation facets.
//!
//! Everything here is plain data plus traits: no display-protocol, keyboard-map or
//! window-manager hint type
//! crosses this boundary. Identities (`WindowId`, `WorkspaceId`, `OutputId`) are
//! opaque to the tiling core, which may only group and compare them.
//!
//! Each operation lives in its own trait; there is no aggregate trait that
//! hides an operation the adapter does not offer. An absent operation answers
//! `Unsupported`, never a silent no-op.

mod above;
mod background;
mod decorations;
mod focus;
mod fullscreen;
mod geometry;
mod inventory;
pub mod normalize;
mod outputs;
mod picker;
mod refusal_memory;
mod shortcuts;
mod size_limits;
mod workspace;

/// What a mutating request did to the window it targeted.
///
/// `Executed` is the request that changed the state; `NoOp` is the
/// request the observation already satisfied, so nothing was written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestStatus {
    Executed,
    NoOp,
}
pub use above::{WindowAbove, WindowAboveOutcome};
pub use background::{WindowBackground, WindowBackgroundOutcome};
pub use decorations::{DecorationFacet, DecorationOutcome, DecorationRefusal, Decorations};
pub use focus::{FocusOutcome, WarpOutcome, WindowFocusRead, WindowFocusRequest, confirm_focus};
pub use fullscreen::WindowFullscreen;
pub use geometry::{
    GeometryOutcome, GeometryRequest, GeometryStatus, GeometrySubmit, WindowMaximize,
    WindowMinimize, WindowStateOutcome, fit_frame_request, refuses_fixed_resize,
};
pub use inventory::{
    ApplicationName, FrameExtents, MaximumClientSize, MinimumClientSize, OutputId, OutputInfo,
    OutputStorageKey, PRIMARY_OUTPUT_FALLBACK_INDEX, ScreenSpace, Snapshot, WindowFacts,
    WindowInfo, WindowMetadata, WindowState, WindowType, assign_output, executable_name, off_space,
};
pub use outputs::{OutputEnumeration, OutputGeometry, PointerPosition, WorkAreaSource};
pub use picker::{CANCEL_GRACE, PickButton, PickInput, PickMachine, PickStep, PickerFacet};
pub(crate) use refusal_memory::RefusalMemory;
pub use shortcuts::{
    BindingCollision, BindingOwner, ConflictDetection, GNOME_MEDIA_KEY_PREFIX,
    GNOME_OTHER_NON_TEXT_KEYSYMS, GNOME_SHORTCUT_SCRIPT, GlobalHotkeyRegister,
    GlobalHotkeyUnregister, GrabPlan, HotkeyRegisterOutcome, HotkeyRegistrar,
    HotkeyReleaseEvidence, HotkeyUnregisterOutcome, IndexedCollision, KeyBinding, KeyChord,
    LayoutKey, Modifiers, PlannedEntry, PlannedGrab, PlannedRegistration, ProtocolKeymap,
    ShortcutAction, ShortcutForm, ShortcutQueryRequest, ShortcutQueryResult, ShortcutQueryState,
    UnresolvedReason, account_grabbed_ids, account_hotkey_reply, command_outcome_unknown,
    entry_is_unchanged, hotkey_registration_outcome, lock_mask_grab_verdict,
    normalize_reserved_shortcuts, plan_grabs, plan_shortcut_registration, register_hotkeys,
    shortcut_query_deadline, unregister_hotkeys,
};
pub use shortcuts::{
    BindingCollision, BindingOwner, ConflictDetection, GNOME_MEDIA_KEY_PREFIX,
    GNOME_OTHER_NON_TEXT_KEYSYMS, GNOME_SHORTCUT_SCRIPT, GlobalHotkeyRegister,
    GlobalHotkeyUnregister, GrabPlan, HotkeyRegisterOutcome, HotkeyRegistrar,
    HotkeyUnregisterOutcome, IndexedCollision, KeyBinding, KeyChord, LayoutKey, Modifiers,
    PlannedEntry, PlannedGrab, PlannedRegistration, ProtocolKeymap, ShortcutAction, ShortcutForm,
    ShortcutQueryRequest, ShortcutQueryResult, ShortcutQueryState, UnresolvedReason,
    entry_is_unchanged, hotkey_registration_outcome, latin_keys, lock_mask_grab_verdict,
    plan_grabs, plan_shortcut_registration, register_hotkeys, shortcut_query_deadline,
    unregister_hotkeys,
};
pub use size_limits::{WindowSizeLimits, WindowSizeLimitsRead};
pub use workspace::{
    WindowSticky, WindowStickyOutcome, WindowWorkspaceMove, WindowWorkspaceMoveOutcome,
    WorkspaceActivation, WorkspaceActivationOutcome, WorkspaceEnumeration,
};

/// Allocates next positive hotkey id above `used`; `None` means id space is exhausted.
#[must_use]
pub fn next_hotkey_id(used: impl Iterator<Item = i32>) -> Option<i32> {
    used.max().unwrap_or(0).max(0).checked_add(1)
}

#[cfg(test)]
mod hotkey_id_tests {
    use super::next_hotkey_id;

    #[test]
    fn hotkey_ids_start_at_one_and_advance_past_maximum() {
        assert_eq!(next_hotkey_id([].into_iter()), Some(1));
        assert_eq!(next_hotkey_id([1, 7, 3].into_iter()), Some(8));
    }

    #[test]
    fn hotkey_id_exhaustion_does_not_overflow() {
        assert_eq!(next_hotkey_id([i32::MAX].into_iter()), None);
    }
}
