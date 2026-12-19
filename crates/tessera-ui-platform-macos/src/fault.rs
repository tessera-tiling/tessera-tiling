// SPDX-License-Identifier: GPL-3.0-or-later
//! Fault port: lets a caller make the two native calls a healthy Mac never fails (`NSPasteboard`
//! refusing text, `CFFileDescriptorCreate` returning nothing) fail on purpose, so a test can
//! prove the message that reaches the user comes from the catalog. The caller injects a
//! [`FaultSource`]; [`NoFaults`] is what every production path uses.

/// A native call a [`FaultSource`] can make fail.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeFault {
    /// `NSPasteboard` refuses the text of the tray's "Copy report".
    PasteboardRefused,
    /// `CFFileDescriptorCreate` returns no descriptor in `watch_descriptor`.
    FileDescriptorCreate,
}

/// Decides, before a native call, whether it must fail.
pub trait FaultSource {
    /// Whether `fault` was armed; arming is consumed by the answer.
    fn take(&self, fault: NativeFault) -> bool;
}

/// The source of every production path: no call fails.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoFaults;

impl FaultSource for NoFaults {
    fn take(&self, _fault: NativeFault) -> bool {
        false
    }
}
