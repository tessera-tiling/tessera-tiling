// SPDX-License-Identifier: GPL-3.0-or-later
//! Whether the WinUI 3 runtime can run, decided from facts read before the reactor
//! is called: the reactor shows a message box and returns an error when the runtime
//! is missing, and the Preferences window must fall back to Win32 instead.

/// What the machine and the executable tell about the runtime.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuntimeFacts {
    /// The executable manifest declares the self-contained runtime.
    pub self_contained_marker: bool,
    /// The runtime library sits next to the executable.
    pub runtime_beside_exe: bool,
    /// The framework package of the runtime is installed for this user.
    pub framework_installed: bool,
}

/// Why WinUI 3 cannot run here.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum Unavailable {
    /// The manifest declares the runtime beside the executable, and it is not there.
    #[error("self-contained runtime files are missing")]
    RuntimeFilesMissing,
    /// No self-contained runtime and no installed framework package.
    #[error("the Windows App Runtime framework package is not installed")]
    FrameworkNotInstalled,
}

/// The pure decision: the self-contained runtime when the manifest names it, the
/// installed framework otherwise.
pub fn decide(facts: RuntimeFacts) -> Result<(), Unavailable> {
    if facts.self_contained_marker {
        return facts
            .runtime_beside_exe
            .then_some(())
            .ok_or(Unavailable::RuntimeFilesMissing);
    }
    facts
        .framework_installed
        .then_some(())
        .ok_or(Unavailable::FrameworkNotInstalled)
}
