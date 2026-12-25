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

/// Why a menu, text or image is outside the indicator's bounds.
#[derive(Debug, Eq, Error, PartialEq)]
pub enum IndicatorExcess {
    #[error("the indicator exceeds {limit}: {found}")]
    TooLarge { limit: &'static str, found: usize },
    #[error("the indicator carries an image that is not the indicator image size in RGBA")]
    BadImage,
}

/// One entry of an indicator menu, as far as the bounds see it.
pub trait IndicatorEntry: Sized {
    /// Every string the entry shows or speaks.
    fn texts(&self) -> impl Iterator<Item = &str>;
    /// The entry's image pixels, empty without one.
    fn image(&self) -> &[u8];
    /// The entries of the menu this entry opens.
    fn children(&self) -> &[Self];
}

impl IndicatorLimits {
    /// Bytes of one indicator image in straight-alpha RGBA.
    #[must_use]
    pub const fn image_bytes(&self) -> usize {
        self.image_width * self.image_height * 4
    }

    /// Refuses a text of more than `max_text` characters.
    pub fn check_text(&self, value: &str) -> Result<(), IndicatorExcess> {
        let found = value.chars().count();
        if found > self.max_text {
            return Err(IndicatorExcess::TooLarge {
                limit: "the text length",
                found,
            });
        }
        Ok(())
    }

    /// Refuses pixels that are neither empty nor one image of the indicator size.
    pub fn check_image(&self, bytes: &[u8]) -> Result<(), IndicatorExcess> {
        if !bytes.is_empty() && bytes.len() != self.image_bytes() {
            return Err(IndicatorExcess::BadImage);
        }
        Ok(())
    }

    /// Refuses a menu nested deeper than `max_depth`, holding more than `max_items` entries
    /// across all its levels, or carrying a text or image outside the bounds.
    pub fn check_menu<E: IndicatorEntry>(&self, entries: &[E]) -> Result<(), IndicatorExcess> {
        self.check_level(entries, 1, &mut 0)
    }

    fn check_level<E: IndicatorEntry>(
        &self,
        entries: &[E],
        depth: usize,
        count: &mut usize,
    ) -> Result<(), IndicatorExcess> {
        if !entries.is_empty() && depth > self.max_depth {
            return Err(IndicatorExcess::TooLarge {
                limit: "the submenu depth",
                found: depth,
            });
        }
        for entry in entries {
            *count += 1;
            if *count > self.max_items {
                return Err(IndicatorExcess::TooLarge {
                    limit: "the entry count",
                    found: *count,
                });
            }
            entry.texts().try_for_each(|text| self.check_text(text))?;
            self.check_image(entry.image())?;
            self.check_level(entry.children(), depth + 1, count)?;
        }
        Ok(())
    }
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
