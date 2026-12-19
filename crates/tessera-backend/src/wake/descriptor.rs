// SPDX-License-Identifier: GPL-3.0-or-later
//! The Windows form of [`crate::WakeDescriptor`]: a borrowed kernel wait object.
//!
//! A Windows session wakes its caller on a kernel object the caller can wait
//! on (`WaitForSingleObject` / `MsgWaitForMultipleObjectsEx` need the
//! `SYNCHRONIZE` access right): in practice an event handle the adapter owns.
//! The type keeps `std::os::windows::io::BorrowedHandle` out of the
//! `SessionDriver` signature, so an adapter names one neutral type. It does
//! not hide the std handle types from callers: the wrapper implements
//! `AsHandle` and `AsRawHandle`, converts `From<BorrowedHandle>`, and
//! `try_clone_to_owned` returns an `OwnedHandle`. The contract is the
//! operations the caller may rely on: the identity of the object (stable
//! across calls), a duplicate it can own and sleep on, and the raw handle for
//! the wait call itself.

use std::io;
use std::os::windows::io::{AsHandle, AsRawHandle, BorrowedHandle, OwnedHandle, RawHandle};

/// A kernel wait object borrowed from the session that owns it.
#[derive(Clone, Copy, Debug)]
pub struct WakeDescriptor<'a>(BorrowedHandle<'a>);

impl<'a> WakeDescriptor<'a> {
    /// Borrows the wait object `owner` holds. `owner` stays responsible for
    /// closing it; the borrow cannot outlive `owner`.
    #[must_use]
    pub fn borrow(owner: &'a impl AsHandle) -> Self {
        Self(owner.as_handle())
    }

    /// The object's identity: equal for two borrows of the same kernel
    /// handle, which is what the session contract compares across calls.
    #[must_use]
    pub fn identity(self) -> usize {
        self.0.as_raw_handle() as usize
    }

    /// Duplicates the handle (`DuplicateHandle`, same access) so the caller
    /// owns a copy that outlives the borrow. The duplicate refers to the same
    /// kernel object, so it is signaled exactly when the original is.
    ///
    /// # Errors
    /// Returns the OS error when the handle cannot be duplicated.
    pub fn try_clone_to_owned(self) -> io::Result<OwnedHandle> {
        self.0.try_clone_to_owned()
    }
}

impl AsHandle for WakeDescriptor<'_> {
    fn as_handle(&self) -> BorrowedHandle<'_> {
        self.0
    }
}

impl AsRawHandle for WakeDescriptor<'_> {
    fn as_raw_handle(&self) -> RawHandle {
        self.0.as_raw_handle()
    }
}

impl<'a> From<BorrowedHandle<'a>> for WakeDescriptor<'a> {
    fn from(handle: BorrowedHandle<'a>) -> Self {
        Self(handle)
    }
}
