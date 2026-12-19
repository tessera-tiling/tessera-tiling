// SPDX-License-Identifier: GPL-3.0-or-later
//! Win32 message-loop runtime: timers (`SetTimer`), cross-thread wakes (`PostMessageW`),
//! clipboard writes, and loop control on a hidden window of the UI thread. Off Windows
//! the runtime is a no-op stub whose wakes and clipboard writes fail explicitly.

use std::time::Duration;

use tessera_ui::{Timers, UiRuntimeError, WakeRegistration, WakeTrigger};

#[cfg(windows)]
mod native;

#[cfg(windows)]
pub use native::Runtime;

/// Off Windows there is no message loop, window, or clipboard: a timer request is dropped
/// (never run early), a wake registration is refused, and the clipboard fails.
#[cfg(not(windows))]
#[derive(Default)]
pub struct Runtime;

#[cfg(not(windows))]
impl Runtime {
    pub fn every(&self, _interval: Duration, _callback: Box<dyn FnMut() -> bool>) {}

    pub fn once_after(&self, _delay: Duration, _callback: Box<dyn FnOnce()>) {}

    pub fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), UiRuntimeError> {
        Err(UiRuntimeError::Unsupported)
    }

    pub fn run(&self) {}

    pub fn quit(&self) {}

    pub fn copy_text(&self, _text: &str) -> Result<(), crate::error::Win32NativeError> {
        Err(crate::error::Win32NativeError::from(
            crate::error::NativeFailure::ClipboardBlockLock,
        ))
    }
}

impl Timers for Runtime {
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        Runtime::every(self, interval, callback);
    }

    fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), UiRuntimeError> {
        Runtime::register_wake(self, callback)
    }

    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        Runtime::once_after(self, delay, callback);
    }
}
