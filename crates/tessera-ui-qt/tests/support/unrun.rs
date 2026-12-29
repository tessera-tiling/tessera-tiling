// SPDX-License-Identifier: GPL-3.0-or-later
//! What a Qt test binary that starts Qt reports when it, or one test, cannot run: the reason
//! (`Unrun`) and the count of tests that skipped themselves. The skip that binary-wide reports
//! build on lives in `unrun_binary`, which a host without Qt shares.

use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "unrun_binary.rs"]
pub mod binary;

pub use binary::unrun;

/// Tests that skipped themselves for a missing tool or module in this process: a Tier 4 binary
/// exits 3 when it is above zero.
pub static TOOL_SKIPPED: AtomicUsize = AtomicUsize::new(0);

/// Tests that skipped themselves in this process.
pub static SKIPPED: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static REASON: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

pub fn set_reason(reason: &str) {
    REASON.with_borrow_mut(|value| *value = Some(reason.to_owned()));
}

pub fn take_reason() -> Option<String> {
    REASON.with_borrow_mut(Option::take)
}

/// Why a case cannot run: a missing tool or module, or a profile it does not belong to.
pub enum Unrun {
    Tool(String),
    Profile(String),
}
impl Unrun {
    pub fn reason(&self) -> &str {
        match self {
            Self::Tool(reason) | Self::Profile(reason) => reason,
        }
    }
}

impl Unrun {
    /// The selected binary cannot run; both reasons prevent a pass.
    pub fn report(self, name: &str) -> ExitCode {
        match self {
            Self::Tool(reason) | Self::Profile(reason) => unrun(name, &reason),
        }
    }
}

/// How many tests skipped for a missing tool or module so far.
pub fn tool_skipped() -> usize {
    TOOL_SKIPPED.load(Ordering::Relaxed)
}

/// How many tests skipped themselves so far.
pub fn skipped() -> usize {
    SKIPPED.load(Ordering::Relaxed)
}
