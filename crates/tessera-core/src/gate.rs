// SPDX-License-Identifier: GPL-3.0-or-later
//! The port that decides, before any effect, whether a command may run.
//!
//! The core gates nothing itself: a build with no extension uses [`AllowAll`],
//! and an extension that sells a feature registers its own [`CommandGate`].

use crate::Command;

/// Why a gate refused a command: the catalog id of the message the user reads,
/// and the exit status a command-line refusal ends with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GateRefusal {
    pub message_id: &'static str,
    pub exit_status: u8,
}

/// What a gate answers for one command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GateDecision {
    Allowed,
    Refused(GateRefusal),
}

/// Decides whether a command may run, before the reducer or any effect sees it.
pub trait CommandGate {
    fn decide(&self, command: &Command) -> GateDecision;
}

/// The gate of a build with no extension: every command may run.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AllowAll;

impl CommandGate for AllowAll {
    fn decide(&self, _command: &Command) -> GateDecision {
        GateDecision::Allowed
    }
}
