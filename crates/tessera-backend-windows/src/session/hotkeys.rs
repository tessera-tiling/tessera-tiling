// SPDX-License-Identifier: GPL-3.0-or-later
//! Global hotkeys over `RegisterHotKey` and `UnregisterHotKey`.

use tessera_backend::facets::{
    BindingOwner, GlobalHotkeyRegister, GlobalHotkeyUnregister, HotkeyRegisterOutcome,
    HotkeyRegistrar, HotkeyUnregisterOutcome, KeyBinding, replace_hotkeys, unregister_hotkeys,
};
use tessera_backend::operation::OperationResult;
use tessera_backend::{BackendError, BackendOperation, FaultKind};

use crate::client::Win32Client;
use crate::contracts::Win32Keymap;
use crate::error::Win32CallError;
use crate::session::WindowsUser32Session;
use crate::types::ERROR_HOTKEY_ALREADY_REGISTERED;

struct Win32HotkeyRegistrar<'a, C: Win32Client + 'static> {
    session: &'a WindowsUser32Session<C>,
}

impl<C: Win32Client + 'static> HotkeyRegistrar for Win32HotkeyRegistrar<'_, C> {
    type Slot = (u32, u32);
    type Keymap = Win32Keymap;

    fn keymap(&self) -> &Self::Keymap {
        &Win32Keymap
    }

    fn install_grab(
        &mut self,
        slot: &Self::Slot,
        binding: &KeyBinding,
    ) -> Result<Option<BindingOwner>, BackendError> {
        let &(mods, vk) = slot;
        let mut hotkeys = self.session.hotkeys.borrow_mut();
        let id = tessera_backend::facets::next_hotkey_id(hotkeys.iter().map(|(id, _)| *id))
            .ok_or_else(|| {
                BackendError::fault(
                    BackendOperation::GlobalHotkeyRegister,
                    FaultKind::Unavailable,
                    "hotkey id space exhausted",
                )
            })?;
        let suppress_repeat = tessera_backend::hotkey_repeat_policy(crate::adapter::WINDOWS_SLUG)
            .is_some_and(|policy| policy.suppresses(binding.action));
        match self
            .session
            .client
            .register_hotkey(id, mods, vk, suppress_repeat)
        {
            Ok(()) => {
                hotkeys.push((id, binding.action));
                Ok(None)
            }
            Err(e) => BindingOwner::hotkey_refusal(
                matches!(
                    e,
                    Win32CallError::ApiError { code, .. }
                        if code == ERROR_HOTKEY_ALREADY_REGISTERED
                ),
                e.to_string(),
            ),
        }
    }

    fn release_all(&mut self) -> Result<bool, BackendError> {
        let mut owned = std::mem::take(&mut *self.session.hotkeys.borrow_mut());
        let had_any = !owned.is_empty();
        while let Some((id, action)) = owned.pop() {
            if let Err(e) = self.session.client.unregister_hotkey(id) {
                // A cancelled or failed unregister leaves the hotkey registered;
                // restore the entries that could not be unregistered so the
                // session's list still mirrors Win32.
                owned.push((id, action));
                *self.session.hotkeys.borrow_mut() = owned;
                return Err(e.backend_error(BackendOperation::GlobalHotkeyUnregister));
            }
        }
        Ok(had_any)
    }
}

impl<C: Win32Client + 'static> GlobalHotkeyRegister for WindowsUser32Session<C> {
    fn poll_reregister_keymap(
        &self,
    ) -> Result<
        Option<tessera_backend::OperationResult<tessera_backend::HotkeyRegisterOutcome>>,
        tessera_backend::BackendError,
    > {
        Ok(None)
    }
    // `conflict_detection` is `RegistrationOnly`: `RegisterHotKey` fails
    // with 1409 when the chord is taken and never names the owner.
    fn conflict_detection(&self) -> tessera_backend::facets::ConflictDetection {
        tessera_backend::facets::ConflictDetection::RegistrationOnly
    }

    fn register(
        &self,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        let mut registrar = Win32HotkeyRegistrar { session: self };
        replace_hotkeys(&mut registrar, bindings, self.clock.as_ref())
    }
}

impl<C: Win32Client + 'static> GlobalHotkeyUnregister for WindowsUser32Session<C> {
    fn unregister(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        let mut registrar = Win32HotkeyRegistrar { session: self };
        unregister_hotkeys(&mut registrar, self.clock.as_ref())
    }
}
