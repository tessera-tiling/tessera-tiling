// SPDX-License-Identifier: GPL-3.0-or-later
//! The session's wake signal: an auto-reset event the hook thread sets when it queues events.
//!
//! The readiness-driven loop sleeps on a duplicate instead of polling every 16 ms; the 1 s
//! heartbeat still bounds a missed signal. Off Windows the signal is a no-op stub, so session
//! construction and the waker plumbing stay host-testable; only the `wake_fd` override (which
//! names the Windows-only `WakeDescriptor`) is Windows-only.
#![allow(unsafe_code)]

use std::io;

#[cfg(windows)]
use std::os::windows::io::{AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
#[cfg(windows)]
use windows::Win32::Foundation::HANDLE;

/// Auto-reset event the producer thread signals when it queues events.
///
/// Auto-reset (not manual): a signal that lands between the drain and the next wait stays latched
/// for that wait, and one signal releases exactly one waiter, which then drains everything queued.
#[derive(Debug)]
pub(crate) struct WindowsWake {
    #[cfg(windows)]
    handle: OwnedHandle,
}

impl WindowsWake {
    /// Creates the unset event.
    ///
    /// # Errors
    ///
    /// Returns the OS error when the event cannot be created; without it the session keeps the
    /// fixed poll.
    pub fn new() -> io::Result<Self> {
        #[cfg(windows)]
        {
            use windows::Win32::System::Threading::CreateEventW;
            // SAFETY: default security, unnamed, auto-reset, initially unset; the fresh handle is
            // owned (a failure is `Err`, never a null handle).
            let handle =
                unsafe { CreateEventW(None, false, false, None) }.map_err(io::Error::from)?;
            // SAFETY: the handle above is live and owned; it closes with `OwnedHandle`.
            let owned = unsafe { OwnedHandle::from_raw_handle(handle.0) };
            Ok(Self { handle: owned })
        }
        #[cfg(not(windows))]
        {
            Ok(Self {})
        }
    }

    /// Signals the event: a sleeping loop wakes for the drain. Never blocks; a signal with no
    /// waiter stays latched until the next wait.
    pub fn signal(&self) {
        #[cfg(windows)]
        {
            use windows::Win32::System::Threading::SetEvent;
            // SAFETY: `handle` is a live event owned by `self`.
            let _ = unsafe { SetEvent(HANDLE(self.handle.as_raw_handle())) };
        }
    }
}

#[cfg(windows)]
impl AsHandle for WindowsWake {
    fn as_handle(&self) -> BorrowedHandle<'_> {
        self.handle.as_handle()
    }
}
