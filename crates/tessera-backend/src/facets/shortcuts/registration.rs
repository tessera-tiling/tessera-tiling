// SPDX-License-Identifier: GPL-3.0-or-later
//! Global hotkey registration: the register and unregister ports and their outcomes.

use std::collections::HashSet;
use std::hash::Hash;

use super::{
    BindingCollision, BindingOwner, ConflictDetection, KeyBinding, ProtocolKeymap,
    plan_shortcut_registration,
};
use crate::operation::{Clock, OperationResult};
use crate::registry::BackendError;
use crate::registry::BackendSlug;

/// Which registered shortcuts suppress repeated key presses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HotkeyRepeatPolicy {
    /// Suppress repeats for every registered shortcut.
    SuppressAll,
    /// Suppress repeats only for the shortcut that opens the shortcuts guide.
    SuppressShowShortcuts,
}

impl HotkeyRepeatPolicy {
    /// Whether this action's repeated key presses are suppressed.
    #[must_use]
    pub const fn suppresses(self, action: super::ShortcutAction) -> bool {
        match self {
            Self::SuppressAll => true,
            Self::SuppressShowShortcuts => matches!(action, super::ShortcutAction::ShowShortcuts),
        }
    }
}

/// Gets the repeat policy for a backend identity.
#[must_use]
pub fn hotkey_repeat_policy(backend: BackendSlug) -> Option<HotkeyRepeatPolicy> {
    match backend.as_str() {
        "windows" => Some(HotkeyRepeatPolicy::SuppressAll),
        "xfwm4" => Some(HotkeyRepeatPolicy::SuppressShowShortcuts),
        _ => None,
    }
}
/// What registering global keyboard shortcuts achieved.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HotkeyRegisterOutcome {
    /// Shortcut bindings were registered with the window manager or display server.
    Executed { collisions: Vec<BindingCollision> },
    /// No changes to active hotkey registrations were needed.
    NoOp { collisions: Vec<BindingCollision> },
}

impl HotkeyRegisterOutcome {
    /// The usable grabs and whether the peer named every sent ID exactly once.
    pub fn account_exact_grabs(
        sent: impl IntoIterator<Item = u32>,
        reported: &[u32],
    ) -> (Vec<u32>, bool) {
        let mut missing: HashSet<_> = sent.into_iter().collect();
        let mut grabbed = Vec::with_capacity(reported.len().min(missing.len()));
        for &id in reported {
            if missing.remove(&id) {
                grabbed.push(id);
            }
        }
        let complete = missing.is_empty() && grabbed.len() == reported.len();
        (grabbed, complete)
    }

    pub fn confirmed_reply(
        complete: bool,
        collisions: Vec<BindingCollision>,
        clock: &dyn Clock,
    ) -> OperationResult<Self> {
        if complete {
            OperationResult::applied(Self::Executed { collisions }, clock)
        } else {
            OperationResult::unconfirmed()
        }
    }

    pub fn with_installed_count(self, installed: usize) -> Self {
        match self {
            Self::Executed { collisions } => hotkey_registration_outcome(collisions, installed),
            outcome => outcome,
        }
    }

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
    pub const fn from_released(released: bool) -> Self {
        if released { Self::Executed } else { Self::NoOp }
    }

    #[must_use]
    pub const fn is_executed(self) -> bool {
        matches!(self, Self::Executed)
    }
}

/// Evidence affecting the adapter's locally held routes for a shortcut release.
pub enum HotkeyReleaseEvidence {
    Released,
    Unsupported,
    LinkLost,
    Unconfirmed,
}

impl HotkeyReleaseEvidence {
    /// Interprets the reply of a release that uses the shared operation result.
    pub const fn from_reply<T>(reply: &OperationResult<T>) -> Self {
        match reply {
            OperationResult::Applied { .. } => Self::Released,
            OperationResult::Unsupported { .. } => Self::Unsupported,
            _ => Self::Unconfirmed,
        }
    }

    pub const fn clears_routes(self) -> bool {
        matches!(self, Self::Released | Self::Unsupported | Self::LinkLost)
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

/// Replaces active grabs before installing the new bindings.
pub fn replace_hotkeys<R: HotkeyRegistrar>(
    registrar: &mut R,
    bindings: &[KeyBinding],
    clock: &dyn Clock,
) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
    if registrar.release_all().is_err() {
        return Ok(OperationResult::unconfirmed());
    }
    register_hotkeys(registrar, bindings, clock)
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

/// Order native reservations by their slot and keep the first reservation per slot.
pub fn normalize_reserved_shortcuts<T, K: Ord>(reservations: &mut Vec<T>, slot: impl Fn(&T) -> K) {
    reservations.sort_by_key(&slot);
    reservations.dedup_by_key(|item| slot(item));
}

/// Account for a reply that can report both grabs and refused IDs. Confirmed grabs remain
/// usable after an incomplete reply. Duplicate grab IDs represent one grab.
pub fn account_hotkey_reply(
    bindings: &[KeyBinding],
    base: u32,
    sent: impl IntoIterator<Item = u32>,
    registered_by_peer: &[u32],
    refused_locally: Vec<(u32, BindingCollision)>,
    refused_by_peer: impl IntoIterator<Item = (u32, BindingOwner)>,
) -> (Vec<u32>, Vec<(u32, BindingCollision)>, bool) {
    let sent: HashSet<_> = sent.into_iter().collect();
    let binding_of = |id: u32| bindings.get(usize::try_from(id.checked_sub(base)?).ok()?);
    let mut complete = true;
    let mut registered = Vec::new();
    let mut grabbed = HashSet::new();
    for &id in registered_by_peer {
        match binding_of(id).filter(|_| sent.contains(&id)) {
            Some(_) => {
                if grabbed.insert(id) {
                    registered.push(id);
                }
            }
            None => complete = false,
        }
    }
    let mut collisions = refused_locally;
    let mut refused = HashSet::new();
    for (id, owner) in refused_by_peer {
        let Some(binding) = binding_of(id).filter(|_| sent.contains(&id)) else {
            complete = false;
            continue;
        };
        if grabbed.contains(&id) || !refused.insert(id) {
            complete = false;
            continue;
        }
        collisions.push((
            id,
            BindingCollision {
                binding: binding.clone(),
                owner,
            },
        ));
    }
    complete &= sent
        .iter()
        .all(|id| grabbed.contains(id) || refused.contains(id));
    collisions.sort_by_key(|(id, _)| *id);
    (registered, collisions, complete)
}

/// A transport with no answer cannot distinguish a lost request from a lost reply.
pub const fn command_outcome_unknown(deadline_elapsed: bool, interleaved_limit: bool) -> bool {
    deadline_elapsed || interleaved_limit
}

#[cfg(test)]
mod reservation_tests {
    use super::normalize_reserved_shortcuts;

    #[test]
    fn reservations_are_ordered_and_keep_the_first_of_each_slot() {
        let mut found = vec![(2, 'b'), (1, 'a'), (2, 'c'), (1, 'd')];
        normalize_reserved_shortcuts(&mut found, |entry| entry.0);
        assert_eq!(found, [(1, 'a'), (2, 'b')]);

        let mut flipped = vec![(2, 'c'), (1, 'd'), (2, 'b'), (1, 'a')];
        normalize_reserved_shortcuts(&mut flipped, |entry| entry.0);
        assert_eq!(flipped, [(1, 'd'), (2, 'c')]);
    }
}
