// SPDX-License-Identifier: GPL-3.0-or-later
//! The byte-level channel to the panel indicator the GNOME Shell extension draws.
//!
//! The backend carries the indicator payload as opaque JSON and reports what the extension
//! answered (`indicator_publish`, `indicator_remove`, `indicator_activated`). The meaning of the
//! payload, its menu model and its limits belong to the UI service that draws through the
//! channel; the constants here are only the limits the shipped extension enforces
//! (`extension/policy.js`).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::client::GnomeIpcClient;
use crate::error::GnomeIpcError;

/// The operation name the extension announces when it can draw the indicator.
pub const INDICATOR_OPERATION: &str = "indicator_publish";

/// Most entries one indicator carries, submenu entries included.
pub const MAX_INDICATOR_ITEMS: usize = 64;
/// Deepest nesting of submenus.
pub const MAX_INDICATOR_DEPTH: usize = 2;
/// Longest label, tooltip or hint, in characters.
pub const MAX_INDICATOR_TEXT: usize = 256;
/// Width, in pixels, of the panel icon and of a layout thumbnail.
pub const INDICATOR_IMAGE_WIDTH: usize = 30;
/// Height, in pixels, of the panel icon and of a layout thumbnail.
pub const INDICATOR_IMAGE_HEIGHT: usize = 19;
/// Bytes of one raw RGBA image (the panel icon or a layout thumbnail).
pub const INDICATOR_IMAGE_BYTES: usize = INDICATOR_IMAGE_WIDTH * INDICATOR_IMAGE_HEIGHT * 4;

/// Opacity (0..=255) of the panel icon while windows are not organized.
pub const INDICATOR_DIMMED_OPACITY: u8 = 110;
/// The theme icon shown when the publication carries no pixels.
pub const INDICATOR_FALLBACK_ICON: &str = "view-grid-symbolic";
/// Colour of the shortcut hint beside an entry (CSS), and its left padding in pixels.
pub const INDICATOR_HINT_COLOR: &str = "rgba(255, 255, 255, 0.55)";
pub const INDICATOR_HINT_PADDING_PX: u32 = 24;
/// Every entry kind the extension can draw, as it is spelled on the wire.
pub const INDICATOR_KINDS: [&str; 6] =
    ["action", "check", "radio", "separator", "header", "submenu"];

/// What the extension answered to a publication.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndicatorPublished {
    pub epoch: u64,
    pub operation_id: u64,
    pub seq: u64,
}

/// What the extension answered to a removal.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndicatorRemoved {
    pub epoch: u64,
    pub operation_id: u64,
}

/// Why an indicator was not drawn.
#[derive(Debug, Error)]
pub enum IndicatorChannelError {
    #[error("the extension does not draw the panel indicator")]
    Unsupported,
    #[error("the indicator payload is not a JSON object with a numeric `seq`")]
    Malformed,
    #[error("the extension refused the indicator: {0}")]
    Refused(String),
    #[error("the extension did not confirm the indicator")]
    Unconfirmed,
    #[error("the extension connection failed")]
    Connection(#[from] GnomeIpcError),
}

/// Called with `(publication seq, entry id)` when the user picks an entry.
pub type ActivationSink = Arc<dyn Fn(u64, u32) + Send + Sync>;

/// The daemon's handle on the indicator of the extension its session is connected to.
#[derive(Clone)]
pub struct GnomeIndicatorChannel {
    client: Arc<Mutex<GnomeIpcClient>>,
}

impl GnomeIndicatorChannel {
    pub const fn new(client: Arc<Mutex<GnomeIpcClient>>) -> Self {
        Self { client }
    }

    fn client(&self) -> MutexGuard<'_, GnomeIpcClient> {
        self.client.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the connected extension announced that it draws the indicator.
    pub fn available(&self) -> bool {
        self.client().indicator_announced()
    }

    /// Where activations go. Replaces the previous sink.
    pub fn set_sink(&self, sink: ActivationSink) {
        self.client().set_indicator_sink(Some(sink));
    }

    /// Stops reporting activations.
    pub fn clear_sink(&self) {
        self.client().set_indicator_sink(None);
    }

    /// Draws the JSON `payload`; returns once the extension confirmed it shows it.
    pub fn publish(&self, payload: &[u8]) -> Result<(), IndicatorChannelError> {
        self.client().publish_indicator(payload)
    }

    /// Takes the indicator off the panel. Nothing to remove is not an error.
    pub fn remove(&self) -> Result<(), IndicatorChannelError> {
        match self.client().remove_indicator() {
            Err(IndicatorChannelError::Unsupported) => Ok(()),
            other => other,
        }
    }
}
