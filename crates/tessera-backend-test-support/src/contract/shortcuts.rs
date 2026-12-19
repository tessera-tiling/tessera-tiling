// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcut cases: global hotkey registration and release.

use super::fakes::FacetDriver;
use super::{ContractFixture, ContractSubject};
use tessera_backend::facets::{
    BindingOwner, GlobalHotkeyRegister, GlobalHotkeyUnregister, KeyBinding, KeyChord, Modifiers,
    ShortcutAction,
};
use tessera_backend::operation::OperationResult;
use tessera_backend::registry::BackendError;
use tessera_backend::timing::BACKEND_CALL_TIMEOUT;
use tessera_backend::{HotkeyRegisterOutcome, HotkeyUnregisterOutcome};

use super::session::Timeline;
use tessera_core::ops::POLL_STEP;

/// A chord owned by another client in the session.
pub fn chord(key: &str, control: bool, alt: bool) -> KeyChord {
    KeyChord {
        key: key.to_owned(),
        modifiers: Modifiers {
            control,
            alt,
            ..Modifiers::NONE
        },
    }
}

fn key_binding(chord: KeyChord, action: ShortcutAction) -> KeyBinding {
    KeyBinding { chord, action }
}

pub(super) fn shortcuts_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let (Some(register), Some(unregister)) = (subject.hotkey_register, subject.hotkey_unregister)
    else {
        return vec!["shortcut.operation-missing".to_owned()];
    };
    shortcut_violations(subject.timeline(), register, unregister, fixture)
}

fn release(unregister: &dyn GlobalHotkeyUnregister, found: &mut Vec<String>) {
    match unregister.unregister() {
        Ok(OperationResult::Applied { .. }) => {}
        Ok(other) => found.push(format!("shortcut.unregister-unexpected: {other:?}")),
        Err(error) => found.push(format!("shortcut.unregister-failed: {error}")),
    }
}

fn registered(
    timeline: &dyn Timeline,
    register: &dyn GlobalHotkeyRegister,
    bindings: &[KeyBinding],
) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
    let result = register.register(bindings)?;
    if !matches!(&result, OperationResult::PendingConfirmation { .. }) {
        return Ok(result);
    }
    let deadline = timeline.now() + BACKEND_CALL_TIMEOUT;
    loop {
        match register.poll_reregister_keymap()? {
            Some(confirmed) => return Ok(confirmed),
            None if timeline.now() < deadline => timeline.pass(POLL_STEP),
            None => return Ok(result),
        }
    }
}
/// Grabs must never steal an occupied chord, must report duplicates, and a
/// release must actually release.
///
/// Contract change: `register` may answer `PendingConfirmation` when the
/// adapter reads its conflict inventory on a worker thread. The contract then
/// drives the confirmation through `poll_reregister_keymap` and requires the
/// same observed outcome, so a registration that is never confirmed is still
/// reported as a violation; an adapter that answers `Applied` itself is
/// unchanged.
pub fn shortcut_violations(
    timeline: &dyn Timeline,
    register: &dyn GlobalHotkeyRegister,
    unregister: &dyn GlobalHotkeyUnregister,
    fixture: &ContractFixture,
) -> Vec<String> {
    let mut found = Vec::new();
    let first = key_binding(chord("j", true, true), ShortcutAction::FocusClockwise);
    let second = key_binding(
        chord("k", true, true),
        ShortcutAction::FocusCounterClockwise,
    );
    let duplicate = key_binding(first.chord.clone(), ShortcutAction::SwapMain);
    let taken = key_binding(fixture.occupied_chord.clone(), ShortcutAction::ToggleFloat);

    match registered(timeline, register, &[]) {
        Ok(OperationResult::Applied { observed, .. }) if observed.collisions().is_empty() => {}
        other => found.push(format!("shortcut.empty-register: {other:?}")),
    }
    release(unregister, &mut found);

    match registered(timeline, register, &[first.clone(), second]) {
        Ok(OperationResult::Applied { observed, .. }) if observed.collisions().is_empty() => {}
        other => found.push(format!("shortcut.free-chords-collided: {other:?}")),
    }
    release(unregister, &mut found);

    match registered(timeline, register, &[first.clone(), duplicate.clone()]) {
        Ok(OperationResult::Applied { observed, .. }) => match observed.collisions() {
            [only] if only.owner == BindingOwner::Duplicate && only.binding == duplicate => {}
            [only] if only.owner == BindingOwner::Duplicate => {
                found.push("shortcut.duplicate-wrong-binding".to_owned());
            }
            _ => found.push(format!("shortcut.duplicate-unreported: {observed:?}")),
        },
        other => found.push(format!("shortcut.register-failed: {other:?}")),
    }
    release(unregister, &mut found);

    match registered(timeline, register, &[first.clone(), taken.clone()]) {
        Ok(OperationResult::Applied { observed, .. }) => match observed.collisions() {
            [only]
                if matches!(
                    only.owner,
                    BindingOwner::Occupied { .. } | BindingOwner::Grabbed | BindingOwner::System
                ) && only.binding == taken => {}
            _ => found.push(format!("shortcut.occupied-chord-stolen: {observed:?}")),
        },
        other => found.push(format!("shortcut.register-failed: {other:?}")),
    }
    release(unregister, &mut found);

    // Releasing twice must stay harmless.
    release(unregister, &mut found);

    // Registering again without a release replaces the set Tessera owns: the
    // adapter's own earlier grab is not a collision.
    match registered(timeline, register, std::slice::from_ref(&first)) {
        Ok(OperationResult::Applied { observed, .. }) if observed.collisions().is_empty() => {}
        other => found.push(format!("shortcut.register-failed: {other:?}")),
    }
    match registered(timeline, register, std::slice::from_ref(&first)) {
        Ok(OperationResult::Applied { observed, .. }) if observed.collisions().is_empty() => {}
        other => found.push(format!(
            "shortcut.reregister-collides-with-itself: {other:?}"
        )),
    }
    release(unregister, &mut found);

    // After a release the same chord must be grabbable again.
    let _ = registered(timeline, register, std::slice::from_ref(&first));
    release(unregister, &mut found);
    match registered(timeline, register, std::slice::from_ref(&first)) {
        Ok(OperationResult::Applied { observed, .. }) if observed.collisions().is_empty() => {}
        other => found.push(format!("shortcut.unregister-leaks-grabs: {other:?}")),
    }
    release(unregister, &mut found);
    found
}

impl GlobalHotkeyRegister for FacetDriver {
    fn poll_reregister_keymap(
        &self,
    ) -> Result<
        Option<tessera_backend::OperationResult<tessera_backend::HotkeyRegisterOutcome>>,
        tessera_backend::BackendError,
    > {
        Ok(None)
    }
    fn conflict_detection(&self) -> tessera_backend::facets::ConflictDetection {
        tessera_backend::facets::ConflictDetection::RegistrationOnly
    }

    fn register(
        &self,
        _bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: HotkeyRegisterOutcome::Executed {
                collisions: Vec::new(),
            },
            at: self.now(),
        })
    }
}

impl GlobalHotkeyUnregister for FacetDriver {
    fn unregister(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: HotkeyUnregisterOutcome::Executed,
            at: self.now(),
        })
    }
}
