// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::facets::{HotkeyRegistrar, register_hotkeys, unregister_hotkeys};

use super::*;

struct MacOsHotkeyRegistrar<'a, C: AxClient> {
    session: &'a MacOsAxSession<C>,
    keymap: MacOsKeymap<'a>,
    held: &'a mut Vec<HotkeyRegistration>,
    pending: Vec<HotkeyRegistration>,
}

impl<'a, C: AxClient> HotkeyRegistrar for MacOsHotkeyRegistrar<'a, C> {
    type Slot = (u32, u32);
    type Keymap = MacOsKeymap<'a>;

    fn keymap(&self) -> &Self::Keymap {
        &self.keymap
    }

    fn install_grab(
        &mut self,
        slot: &Self::Slot,
        binding: &KeyBinding,
    ) -> Result<Option<BindingOwner>, BackendError> {
        let (key_code, modifiers) = *slot;
        match self.session.client.register_hotkey(
            key_code,
            modifiers,
            self.session.press_sink(&binding.action),
        ) {
            Ok(registration) => {
                self.pending.push(registration);
                Ok(None)
            }
            // `pending` drops with the registrar on error: nothing stays half registered.
            Err(error) => BindingOwner::hotkey_refusal(
                matches!(error, HotkeyError::Taken),
                format!("{}: {error}", binding.chord),
            ),
        }
    }

    fn release_all(&mut self) -> Result<bool, BackendError> {
        let mut released = std::mem::take(self.held);
        if released.is_empty() {
            return Ok(false);
        }
        while let Some(mut reg) = released.pop() {
            if let Err(err) = reg.unregister() {
                released.push(reg);
                *self.held = released;
                return Err(BackendError::protocol(
                    tessera_backend::BackendOperation::GlobalHotkeyUnregister,
                    err.to_string(),
                ));
            }
        }
        Ok(true)
    }
}

impl<C: AxClient> GlobalHotkeyRegister for MacOsAxSession<C> {
    fn poll_reregister_keymap(
        &self,
    ) -> Result<
        Option<tessera_backend::OperationResult<tessera_backend::HotkeyRegisterOutcome>>,
        tessera_backend::BackendError,
    > {
        Ok(None)
    }
    /// Carbon refuses a chord only when this process already holds it; another process
    /// holding the same chord is not reported by the OS. The OS does list the chords it
    /// reserves for itself (`CopySymbolicHotKeys`), so those are authoritative; a client that
    /// cannot read them leaves the answer open.
    fn conflict_detection(&self) -> ConflictDetection {
        if self.client.system_hotkeys().is_some() {
            ConflictDetection::Authoritative
        } else {
            ConflictDetection::None
        }
    }

    /// Replaces every chord Tessera holds with `bindings`; a chord that cannot be taken is a
    /// collision, never a failure, and an `OSStatus` other than "exists" is an error.
    fn register(
        &self,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        let mut held = write(&self.hotkeys);
        held.clear();
        let system = self.client.system_hotkeys().unwrap_or_default();
        let layout = self.client.keyboard_layout();
        let keymap = MacOsKeymap {
            layout: layout.as_ref(),
            system_hotkeys: &system,
        };
        let mut registrar = MacOsHotkeyRegistrar {
            session: self,
            keymap,
            held: &mut held,
            pending: Vec::with_capacity(bindings.len()),
        };
        let result = register_hotkeys(&mut registrar, bindings, self.clock.as_ref())?;
        let installed = registrar.pending;
        let result = match result {
            OperationResult::Applied {
                observed: HotkeyRegisterOutcome::Executed { collisions },
                at,
            } if installed.is_empty() && !collisions.is_empty() => OperationResult::Applied {
                observed: HotkeyRegisterOutcome::NoOp { collisions },
                at,
            },
            other => other,
        };
        *held = installed;
        Ok(result)
    }
}

impl<C: AxClient> GlobalHotkeyUnregister for MacOsAxSession<C> {
    fn unregister(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        let mut held = write(&self.hotkeys);
        let system = self.client.system_hotkeys().unwrap_or_default();
        let layout = self.client.keyboard_layout();
        let keymap = MacOsKeymap {
            layout: layout.as_ref(),
            system_hotkeys: &system,
        };
        let mut registrar = MacOsHotkeyRegistrar {
            session: self,
            keymap,
            held: &mut held,
            pending: Vec::new(),
        };
        unregister_hotkeys(&mut registrar, self.clock.as_ref())
    }
}

// ── GeometryRequest ─────────────────────────────────────────────────────────

impl<C: AxClient> MacOsAxSession<C> {
    /// What a press of `action`'s chord does: queue the event and wake the loop. Runs on the
    /// thread that delivers the Carbon event, so it only takes the event lock briefly.
    pub(super) fn press_sink(&self, action: &ShortcutAction) -> HotkeySink {
        let events = self.events.clone();
        let action = *action;
        #[cfg(unix)]
        let wake = self.hotkey_wake.clone();
        Arc::new(move || {
            write(&events)
                .queue
                .push(BackendEvent::ShortcutTriggered(action));
            #[cfg(unix)]
            if let Some(wake) = &wake {
                wake.wake();
            }
        })
    }
}
