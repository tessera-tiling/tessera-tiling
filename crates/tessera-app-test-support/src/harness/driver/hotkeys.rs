// SPDX-License-Identifier: GPL-3.0-or-later
//! The fake backend's global hotkey facets.

use std::time::Instant;

use tessera_backend::{
    BackendError, BackendOperation, BindingCollision, BindingOwner, GlobalHotkeyRegister,
    GlobalHotkeyUnregister, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding,
    OperationResult,
};

use super::Driver;

impl GlobalHotkeyRegister for Driver {
    fn conflict_detection(&self) -> tessera_backend::facets::ConflictDetection {
        tessera_backend::facets::ConflictDetection::RegistrationOnly
    }

    fn register(
        &self,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        self.0
            .shortcut_registrations
            .lock()
            .unwrap()
            .push(bindings.to_vec());
        if let Some(hook) = &mut *self.0.on_shortcut_register.lock().unwrap() {
            hook();
        }
        if *self.0.faults.unsupported_hotkeys.lock().unwrap() {
            return Ok(OperationResult::Unsupported {
                reason: tessera_backend::operation::DiagnosticCode::CapabilityUnavailable,
            });
        }
        if *self.0.faults.shortcut_confirmation_timeout.lock().unwrap() {
            return Ok(OperationResult::Partial {
                observed: None,
                detail: tessera_backend::DiagnosticCode::ConfirmationTimeout,
            });
        }
        let fail_once = {
            let mut fail_once = self.0.faults.fail_shortcut_register_once.lock().unwrap();
            std::mem::take(&mut *fail_once)
        };
        if fail_once || *self.0.faults.fail_shortcut_register.lock().unwrap() {
            return Err(BackendError::protocol(
                BackendOperation::GlobalHotkeyRegister,
                "mock registration failure",
            ));
        }
        let collisions = if *self.0.faults.shortcut_collision.lock().unwrap() {
            bindings
                .first()
                .cloned()
                .map(|binding| BindingCollision {
                    binding,
                    owner: BindingOwner::Occupied {
                        owner: Some("xfce-test".into()),
                    },
                })
                .into_iter()
                .collect()
        } else {
            Vec::new()
        };
        Ok(OperationResult::Applied {
            observed: HotkeyRegisterOutcome::Executed { collisions },
            at: Instant::now(),
        })
    }
    fn poll_reregister_keymap(
        &self,
    ) -> Result<Option<OperationResult<HotkeyRegisterOutcome>>, BackendError> {
        if std::mem::take(&mut *self.0.faults.shortcut_poll_failure.lock().unwrap()) {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::GlobalHotkeyRegister,
                "mock failure",
            ));
        }
        Ok(None)
    }
}

impl GlobalHotkeyUnregister for Driver {
    fn unregister(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        if *self.0.faults.fail_shortcut_unregister.lock().unwrap() {
            return Err(BackendError::protocol(
                BackendOperation::GlobalHotkeyUnregister,
                "mock unregistration failure",
            ));
        }
        self.0.record("shortcuts:unregister".into());
        Ok(OperationResult::Applied {
            observed: HotkeyUnregisterOutcome::Executed,
            at: Instant::now(),
        })
    }
}
