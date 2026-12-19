// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut facet: passive key grabs that never take an XFCE chord.
//!
//! Mirrors upstream xfwm4-4.20.0 shortcut registration on the root window
//! (`src/screen.c:559-574`, `src/keyboard.c:152-202`) while respecting XFCE shortcuts
//! managed across `/commands/custom/` and `/xfwm4/custom/`
//! (`src/settings.c:567-570`, `:533`, `:1098`).

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use std::time::Instant;

use tessera_backend::facets::{
    ShortcutQueryRequest, ShortcutQueryResult, ShortcutQueryState, hotkey_registration_outcome,
    lock_mask_grab_verdict, shortcut_query_deadline,
};
use tessera_backend::operation::{Clock, OperationTrace};
use tessera_backend::{
    BackendError, BindingCollision, BindingOwner, GlobalHotkeyRegister, GlobalHotkeyUnregister,
    HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding, OperationResult,
};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as XprotoExt;
use x11rb::rust_connection::RustConnection;

use crate::error::protocol_error;
use crate::session::TracedOp;
use crate::session::Xfwm4Session;
use crate::xfwm4::keyboard;
use rustix::event::epoll;
use std::os::fd::BorrowedFd;
use tessera_backend::WakePipe;
use tessera_backend::operation::TraceStage;

mod inventory;
mod keymap;
mod worker;
pub use inventory::*;
pub(crate) use keymap::*;
pub use worker::*;

pub(crate) struct RegisteredGrab {
    pub(crate) grab: keyboard::KeyGrab,
    pub(crate) modifier_masks: Vec<u16>,
}

impl GlobalHotkeyRegister for Xfwm4Session {
    fn conflict_detection(&self) -> tessera_backend::facets::ConflictDetection {
        tessera_backend::facets::ConflictDetection::RegistrationOnly
    }

    /// Registers the bindings without waiting for the XFCE inventory. The query
    /// runs on the worker thread. Its answer confirms this operation through
    /// the path that every tick polls.
    fn register(
        &self,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        // A register replaces the set Tessera owns. It closes the operation
        // still open first. The query it starts cancels the request in flight.
        self.finalize_keymap_ops();
        self.start_keymap_query(bindings)
    }

    fn reregister_keymap(
        &self,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        self.start_keymap_query(bindings)
    }

    fn poll_reregister_keymap(
        &self,
    ) -> Result<Option<OperationResult<HotkeyRegisterOutcome>>, BackendError> {
        // A completion that arrived after the last tick is applied here, so
        // the poll answers without waiting for the next tick.
        self.apply_pending_shortcuts_if_ready()?;
        match self.shortcut_worker.take_outcome() {
            Some(res) => {
                self.finalize_keymap_ops();
                res.map(Some)
            }
            None => Ok(None),
        }
    }
}

impl Xfwm4Session {
    /// Ends the trace of every keymap request still pending: the worker
    /// concluded (or a register/unregister superseded it), so none stays
    /// `Sent` forever.
    fn finalize_keymap_ops(&self) {
        let pending = std::mem::take(&mut self.inner.borrow_mut().pending_keymap_ops);
        let mut trace = OperationTrace::new();
        for op_id in pending {
            trace.record(op_id, TraceStage::Final, self.clock.as_ref());
        }
        self.record_operation_trace(trace);
    }

    /// Starts the xfconf inventory query on the worker thread. It returns the
    /// pending operation that the confirmation completes.
    ///
    /// `register` and `reregister_keymap` return here without waiting for the
    /// query. The worker's answer reaches the session through the completion
    /// slot. The driver's tick applies it, and every tick polls the result
    /// back through `poll_reregister_keymap`.
    fn start_keymap_query(
        &self,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        let op_id = self.next_operation_id();
        let mut trace = OperationTrace::new();
        trace.record(op_id, TraceStage::Sent, self.clock.as_ref());

        self.shortcut_worker.start_query(bindings.to_vec());

        self.inner.borrow_mut().pending_keymap_ops.push(op_id);
        self.record_operation_trace(trace);
        Ok(OperationResult::PendingConfirmation {
            operation_id: op_id,
            deadline: shortcut_query_deadline(self.clock.now()),
        })
    }

    pub(crate) fn apply_pending_shortcuts_if_ready(&self) -> Result<(), BackendError> {
        if let Some(result) = self.shortcut_worker.take_ready_query() {
            match result.occupied {
                Ok(occupied) => {
                    let outcome = self.register_with_occupied(&result.request.bindings, &occupied);
                    self.shortcut_worker.store_outcome(outcome);
                }
                Err(error) => {
                    tessera_backend::trace::log_lost_integration(
                        crate::adapter::XFWM4_SLUG,
                        &format_args!(
                            "asynchronous xfconf-query failed during keymap reregistration error={}",
                            error
                        ),
                    );
                    self.shortcut_worker.store_outcome(Err(error));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn register_with_occupied(
        &self,
        bindings: &[KeyBinding],
        occupied: &[keyboard::OccupiedBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        let _op = TracedOp::begin(self);
        let min_keycode = self.connection.setup().min_keycode;
        let mapping = keyboard_mapping(&self.connection)?;
        let (capslock_mask, numlock_mask, scrolllock_mask) =
            lock_modifier_masks(&self.connection, &mapping)?;

        let keymap =
            keyboard::Keymap::new(min_keycode, mapping.keysyms_per_keycode, mapping.keysyms)
                .map_err(|e| BackendError::malformed("keyboard mapping", e.to_string()))?;

        let plan = keyboard::plan_keycode_grabs(bindings, &keymap, occupied);
        self.release_grabs()?;

        // A key with no keycode is reported for its own binding; the others
        // are still installed.
        let mut collisions = plan.collisions;
        collisions.extend(plan.unresolved.into_iter().map(|entry| BindingCollision {
            binding: entry.binding,
            owner: BindingOwner::Unresolved {
                reason: entry.reason,
            },
        }));
        let mut installed: Vec<(u8, u16)> = Vec::new();
        // Best-effort rollback of grabs the server already confirmed (or
        // that are about to be reported as failed): the caller is returning
        // the original error or a collision, and a second failure here can
        // only come from a connection that is already broken, which the
        // same caller's error reports. The discards below are deliberate.
        let release = |installed: &[(u8, u16)]| {
            for &(keycode, modifiers) in installed {
                let _ = self
                    .connection
                    .ungrab_key(keycode, self.root, modifiers.into());
            }
            let _ = self.connection.flush();
        };
        // Every grab is sent before the first is checked, so the checks cost
        // one round trip, not one per grab.
        // Upstream xfwm4-4.20.0 grabs each keycode on the root window `xroot`
        // (`src/screen.c:559-574`, `src/keyboard.c:152-202`) across all 8 combinations
        // of NumLock, ScrollLock, and LockMask (`src/keyboard.c:169-198`).
        let mut sent = Vec::with_capacity(plan.grabs.len());
        for grab in &plan.grabs {
            let masks = keyboard::lock_variants_with_caps(
                grab.modifiers,
                capslock_mask,
                numlock_mask,
                scrolllock_mask,
            );
            let mut cookies = Vec::with_capacity(masks.len());
            for &mask in &masks {
                match self.connection.grab_key(
                    false,
                    self.root,
                    mask.into(),
                    grab.keycode,
                    x11rb::protocol::xproto::GrabMode::ASYNC,
                    x11rb::protocol::xproto::GrabMode::ASYNC,
                ) {
                    Ok(cookie) => cookies.push((mask, cookie)),
                    Err(error) => {
                        let pending: Vec<(u8, u16)> = sent
                            .iter()
                            .flat_map(|(grab, cookies): &(&keyboard::KeyGrab, Vec<_>)| {
                                cookies.iter().map(|(mask, _)| (grab.keycode, *mask))
                            })
                            .chain(cookies.iter().map(|(mask, _)| (grab.keycode, *mask)))
                            .collect();
                        release(&pending);
                        return Err(protocol_error(
                            tessera_backend::BackendOperation::GlobalHotkeyRegister,
                        )(error));
                    }
                }
            }
            sent.push((grab, cookies));
        }
        let mut registrations = Vec::with_capacity(sent.len());
        let mut failure = None;
        for (grab, cookies) in sent {
            let mut taken = Vec::with_capacity(cookies.len());
            let mut verdicts = Vec::with_capacity(cookies.len());
            for (mask, cookie) in cookies {
                match cookie.check() {
                    Ok(()) => {
                        taken.push(mask);
                        verdicts.push(true);
                    }
                    // Another client holds this chord: it is a collision,
                    // reported like an XFCE shortcut, never a failure.
                    Err(x11rb::errors::ReplyError::X11Error(error))
                        if error.error_kind == x11rb::protocol::ErrorKind::Access =>
                    {
                        verdicts.push(false);
                    }
                    Err(error) => {
                        verdicts.push(false);
                        failure.get_or_insert(protocol_error(
                            tessera_backend::BackendOperation::GlobalHotkeyRegister,
                        )(error));
                    }
                }
            }
            if lock_mask_grab_verdict(verdicts).is_err() {
                // A chord held for only some lock states would fire or not
                // depending on CapsLock: the whole binding is given up.
                let partial: Vec<(u8, u16)> =
                    taken.iter().map(|mask| (grab.keycode, *mask)).collect();
                release(&partial);
                if failure.is_none() {
                    collisions.push(BindingCollision {
                        binding: grab.binding.clone(),
                        owner: BindingOwner::Grabbed,
                    });
                }
                continue;
            }
            installed.extend(taken.iter().map(|mask| (grab.keycode, *mask)));
            registrations.push(RegisteredGrab {
                grab: grab.clone(),
                modifier_masks: taken,
            });
        }
        if let Some(error) = failure {
            release(&installed);
            return Err(error);
        }
        // Every grab was confirmed by `check()` above, which already flushed
        // and waited for the server; this flush has nothing left to send. A
        // broken connection fails the next read, so nothing is reported
        // here that the caller could still act on.
        let _ = self.connection.flush();
        self.inner.borrow_mut().grabs = registrations;

        let outcome = hotkey_registration_outcome(collisions, self.inner.borrow().grabs.len());
        Ok(OperationResult::Applied {
            observed: outcome,
            at: self.clock.now(),
        })
    }
}

impl Xfwm4Session {
    /// The unregister operation: one trace bracket around [`Self::release_grabs`].
    pub(crate) fn ungrab_keys(
        &self,
    ) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        let _op = TracedOp::begin(self);
        self.release_grabs()
    }

    /// Releases every registered grab under the caller's operation id: a
    /// register that replaces grabs is one operation, not two.
    fn release_grabs(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        // upstream xfwm4-4.20.0 `myScreenUngrabKeys` (`src/screen.c:576-585`)
        // and `ungrabKeys` (`src/keyboard.c:204-210`).
        let mut inner = self.inner.borrow_mut();
        let had_grabs = !inner.grabs.is_empty();
        let mut cookies = Vec::new();
        for registered in inner.grabs.iter() {
            for &mod_mask in &registered.modifier_masks {
                let mod_mask = mod_mask.into();
                cookies.push(
                    self.connection
                        .ungrab_key(registered.grab.keycode, self.root, mod_mask)
                        .map_err(protocol_error(
                            tessera_backend::BackendOperation::GlobalHotkeyUnregister,
                        ))?,
                );
            }
        }
        // A request the server rejects is an error, not a released grab: the
        // registry keeps the grabs, so a later unregister asks again.
        for cookie in cookies {
            cookie.check().map_err(protocol_error(
                tessera_backend::BackendOperation::GlobalHotkeyUnregister,
            ))?;
        }
        inner.grabs.clear();
        let outcome = if had_grabs {
            HotkeyUnregisterOutcome::Executed
        } else {
            HotkeyUnregisterOutcome::NoOp
        };
        Ok(OperationResult::Applied {
            observed: outcome,
            at: self.clock.now(),
        })
    }
}

impl GlobalHotkeyUnregister for Xfwm4Session {
    fn unregister(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        self.shortcut_worker.cancel_pending();
        self.finalize_keymap_ops();
        self.ungrab_keys()
    }
}

/// The keycodes of each of the eight modifiers, in modifier order.
fn modifier_rows(keycodes: &[u8], per_modifier: u8) -> std::slice::Chunks<'_, u8> {
    keycodes.chunks(usize::from(per_modifier).max(1))
}

#[cfg(test)]
mod modifier_row_tests {
    use super::modifier_rows;

    /// The server answers zero keycodes per modifier when no modifier has a
    /// key (`xmodmap -e 'clear shift' ...`); `chunks(0)` would panic.
    #[test]
    fn an_empty_modifier_map_has_no_rows_and_does_not_panic() {
        assert_eq!(modifier_rows(&[], 0).count(), 0);
    }

    #[test]
    fn rows_follow_the_per_modifier_stride() {
        let rows: Vec<&[u8]> = modifier_rows(&[1, 2, 3, 4], 2).collect();
        assert_eq!(rows, [&[1, 2][..], &[3, 4][..]]);
    }
}
