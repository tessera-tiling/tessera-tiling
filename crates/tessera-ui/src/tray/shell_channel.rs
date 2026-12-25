// SPDX-License-Identifier: GPL-3.0-or-later
//! The port to a desktop shell extension that draws the tray indicator itself.
//!
//! The extension is reached through a byte-level channel: the UI service composes the payload
//! (a provider's own wire format), the composition root supplies a channel to the session's
//! extension, and neither side learns the other's types.

use std::sync::Arc;

use thiserror::Error;

/// Called with `(publication seq, entry id)` when the user picks an entry of the indicator.
pub type ActivationSink = Arc<dyn Fn(u64, u32) + Send + Sync>;

/// Why the extension did not draw or remove the indicator.
#[derive(Debug, Error)]
pub enum ShellChannelError {
    #[error("the shell extension does not draw an indicator")]
    Unsupported,
    #[error("the shell extension was given a payload it cannot read")]
    Malformed,
    #[error("the shell extension refused the indicator: {0}")]
    Refused(String),
    #[error("the shell extension did not confirm the indicator")]
    Unconfirmed,
    #[error("the shell extension connection failed: {0}")]
    Connection(String),
}

/// Bounds supplied by the connected indicator channel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IndicatorLimits {
    pub max_items: usize,
    pub max_depth: usize,
    pub max_text: usize,
    pub image_width: usize,
    pub image_height: usize,
}

/// The channel to the indicator of the shell extension a session is connected to.
pub trait ShellIndicatorChannel: Send + Sync {
    /// Whether the connected extension announced that it draws the indicator.
    fn available(&self) -> bool;
    /// The limits enforced by the extension.
    fn limits(&self) -> IndicatorLimits;
    /// Where picked entries go. Replaces the previous sink.
    fn set_sink(&self, sink: ActivationSink);
    /// Stops reporting picked entries.
    fn clear_sink(&self);
    /// Draws the indicator described by `payload`; returns once the extension confirmed it.
    fn publish(&self, payload: &[u8]) -> Result<(), ShellChannelError>;
    /// Takes the indicator off the panel. Nothing to remove is not an error.
    fn remove(&self) -> Result<(), ShellChannelError>;
}
