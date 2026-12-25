// SPDX-License-Identifier: GPL-3.0-or-later
//! Global hotkey registration: the register and unregister ports and their outcomes.

use std::hash::Hash;

use super::{
    BindingCollision, BindingOwner, ConflictDetection, KeyBinding, ProtocolKeymap,
    plan_shortcut_registration,
};
use crate::operation::OperationResult;
use crate::registry::BackendError;

/// What registering global keyboard shortcuts achieved.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HotkeyRegisterOutcome {
    /// Shortcut bindings were registered with the window manager or display server.
    Executed { collisions: Vec<BindingCollision> },
    /// No changes to active hotkey registrations were needed.
    NoOp { collisions: Vec<BindingCollision> },
}

impl HotkeyRegisterOutcome {
    #[must_use]
    pub fn collisions(&self) -> &[BindingCollision] {
        match self {
            Self::Executed { collisions } | Self::NoOp { collisions } => collisions,
        }
    }

    #[must_use]
    pub fn into_collisions(self) -> Vec<BindingCollision> {
        match self {
            Self::Executed { collisions } | Self::NoOp { collisions } => collisions,
        }
    }

    #[must_use]
    pub const fn is_noop(&self) -> bool {
        matches!(self, Self::NoOp { .. })
    }

    #[must_use]
    pub const fn is_executed(&self) -> bool {
        matches!(self, Self::Executed { .. })
    }
}

/// Refuses a binding if any lock-modifier grab was refused.
pub fn lock_mask_grab_verdict(results: impl IntoIterator<Item = bool>) -> Result<(), BindingOwner> {
    results
        .into_iter()
        .all(|grabbed| grabbed)
        .then_some(())
        .ok_or(BindingOwner::Grabbed)
}

/// Reports execution when at least one registration succeeded or no collision occurred.
#[must_use]
pub fn hotkey_registration_outcome(
    collisions: Vec<BindingCollision>,
    installed_count: usize,
) -> HotkeyRegisterOutcome {
    if collisions.is_empty() || installed_count > 0 {
        HotkeyRegisterOutcome::Executed { collisions }
    } else {
        HotkeyRegisterOutcome::NoOp { collisions }
    }
}

/// What unregistering global keyboard shortcuts achieved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HotkeyUnregisterOutcome {
    /// Active shortcut grabs were released.
    Executed,
    /// No active grabs were registered.
    NoOp,
}

impl HotkeyUnregisterOutcome {
    #[must_use]
    pub const fn is_executed(self) -> bool {
        matches!(self, Self::Executed)
    }
}

/// Operation for registering global keyboard shortcuts with conflict detection.
pub trait GlobalHotkeyRegister {
    /// Returns the level of conflict detection supported by this adapter.
    fn conflict_detection(&self) -> ConflictDetection;

    /// Installs the bindings that do not collide, and returns every collision as
    /// a diagnostic instead of taking the chord over.
    ///
    /// A call replaces the set Tessera owns; registering the same chord again is
    /// not a collision.
    fn register(
        &self,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError>;

    /// Re-registers global shortcuts after a keymap change, optionally reusing cached
    /// conflict inventory to avoid blocking the event loop on slow IPC queries.
    fn reregister_keymap(
        &self,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        self.register(bindings)
    }

    /// Polls the completed outcome of a pending keymap reregistration, if any. An adapter
    /// whose reregistration completes inside [`Self::reregister_keymap`] has none pending.
    fn poll_reregister_keymap(
        &self,
    ) -> Result<Option<OperationResult<HotkeyRegisterOutcome>>, BackendError>;
}

/// Backend mechanism for installing and releasing global hotkey grabs.
pub trait HotkeyRegistrar {
    /// Platform slot type produced by keymap resolution.
    type Slot: Clone + Eq + Hash;

    /// Keymap used to validate, resolve, and check reserved system shortcuts.
    type Keymap: ProtocolKeymap<Slot = Self::Slot>;

    /// Returns the keymap for this registrar.
    fn keymap(&self) -> &Self::Keymap;

    /// Attempts to install one resolved `binding` at `slot`.
    ///
    /// Returns `Ok(None)` when installed, `Ok(Some(owner))` when refused as a
    /// collision (for example [`BindingOwner::Grabbed`]), or `Err(BackendError)`
    /// when the underlying backend fails.
    fn install_grab(
        &mut self,
        slot: &Self::Slot,
        binding: &KeyBinding,
    ) -> Result<Option<BindingOwner>, BackendError>;

    /// Releases all currently installed grabs, returning `true` if any were active.
    fn release_all(&mut self) -> Result<bool, BackendError>;
}

/// Registers `bindings` through `registrar`, detecting collisions via
/// [`plan_shortcut_registration`] and [`HotkeyRegistrar::install_grab`].
pub fn register_hotkeys<R: HotkeyRegistrar>(
    registrar: &mut R,
    bindings: &[KeyBinding],
    clock: &dyn crate::operation::Clock,
) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
    let planned = plan_shortcut_registration(registrar.keymap(), bindings);
    let mut collisions: Vec<(usize, BindingCollision)> = planned
        .collisions
        .into_iter()
        .map(|entry| (entry.index, entry.collision))
        .collect();
    let mut installed_any = false;
    for entry in planned.entries {
        if let Some(owner) = registrar.install_grab(&entry.slot, &entry.binding)? {
            collisions.push((
                entry.index,
                BindingCollision {
                    binding: entry.binding,
                    owner,
                },
            ));
        } else {
            installed_any = true;
        }
    }
    collisions.sort_by_key(|(index, _)| *index);
    let collisions: Vec<BindingCollision> = collisions.into_iter().map(|(_, c)| c).collect();
    let outcome = if installed_any || !bindings.is_empty() {
        HotkeyRegisterOutcome::Executed { collisions }
    } else {
        HotkeyRegisterOutcome::NoOp { collisions }
    };
    Ok(OperationResult::applied(outcome, clock))
}

/// Releases all active hotkey grabs through `registrar`.
pub fn unregister_hotkeys<R: HotkeyRegistrar>(
    registrar: &mut R,
    clock: &dyn crate::operation::Clock,
) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
    let released = registrar.release_all()?;
    let outcome = if released {
        HotkeyUnregisterOutcome::Executed
    } else {
        HotkeyUnregisterOutcome::NoOp
    };
    Ok(OperationResult::applied(outcome, clock))
}

/// Operation for unregistering global keyboard shortcuts.
pub trait GlobalHotkeyUnregister {
    /// Releases every grab Tessera owns, leaving shortcuts owned by others untouched.
    fn unregister(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError>;
}

/// The prefix of the media keys (`XF86AudioPlay`), none of which types text.
pub const GNOME_MEDIA_KEY_PREFIX: &str = "xf86";

/// Keysyms the Shell may report for a key that types nothing, besides the named keys of the core table
/// (the keypad Enter, the other spellings of Tab, Page Up and Page Down, Print, Pause, Scroll
/// Lock and the Menu key).
pub const GNOME_OTHER_NON_TEXT_KEYSYMS: &[&str] = &[
    "kp_enter",
    "iso_left_tab",
    "prior",
    "next",
    "print",
    "pause",
    "scroll_lock",
    "menu",
];

/// GNOME's script-side implementation of the accelerator guard.
pub const GNOME_SHORTCUT_SCRIPT: &str = include_str!("compositor_shortcuts.js")
    .split_at("// SPDX-License-Identifier: GPL-3.0-or-later\n".len())
    .1;

/// Order native reservations by their slot and keep one per slot.
pub fn normalize_reserved_shortcuts<T, K: Ord>(reservations: &mut Vec<T>, slot: impl Fn(&T) -> K) {
    reservations.sort_unstable_by_key(&slot);
    reservations.dedup_by_key(|item| slot(item));
}

#[cfg(test)]
mod reservation_tests {
    use super::normalize_reserved_shortcuts;

    #[test]
    fn reservations_are_ordered_and_kept_once_per_slot() {
        let mut found = vec![(2, 'b'), (1, 'a'), (2, 'c')];
        normalize_reserved_shortcuts(&mut found, |entry| entry.0);
        assert_eq!(found.iter().map(|e| e.0).collect::<Vec<_>>(), [1, 2]);
    }
}
