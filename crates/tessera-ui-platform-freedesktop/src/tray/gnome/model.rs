// SPDX-License-Identifier: GPL-3.0-or-later
//! What the GNOME Shell extension draws as Tessera's panel indicator, and the limits it checks.
//!
//! The daemon sends the tray menu it already built and localized; the extension only renders
//! it and reports the entry the user picked. The types are neutral strings and numbers that
//! serialize to the extension's JSON payload; the limits equal the ones the shipped extension
//! enforces on receipt (`tessera-backend-gnome/extension/policy.js`), and the composition
//! root's tests assert that they do.

use serde::{Deserialize, Serialize};
use tessera_ui::tray::ShellChannelError;
use thiserror::Error;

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

/// How the extension draws one entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndicatorKind {
    /// A plain clickable entry.
    Action,
    /// An entry with a check mark when `checked`.
    Check,
    /// One choice of an exclusive group: a dot when `checked`.
    Radio,
    /// A line between entries.
    Separator,
    /// A disabled informational line.
    Header,
    /// An entry that opens `children`.
    Submenu,
}

/// One entry of the indicator menu.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndicatorItem {
    /// Opaque; the daemon's index of the entry, sent back on activation.
    pub id: u32,
    pub kind: IndicatorKind,
    /// Already localized.
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub checked: bool,
    /// The key combination, as text, shown beside the label. A hint only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    /// The layout thumbnail beside the label, as raw straight-alpha RGBA pixels of the
    /// indicator image size. The extension draws it without decoding any image format.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thumbnail_rgba: Vec<u8>,
    /// Why the entry needs attention, already localized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attention: Option<String>,
    /// What a screen reader says for an entry that needs attention: the label and the reason
    /// composed by the daemon, already localized. The extension reads it out as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessible_name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<IndicatorItem>,
}

/// Everything the extension draws: the panel icon and the menu.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndicatorPublish {
    /// Grows with every publication; activations name the one they were drawn from.
    pub seq: u64,
    /// The accessible name of the panel button, already localized.
    pub button_name: String,
    /// The accessible name of the panel icon (the panel has no tooltip).
    pub tooltip: String,
    /// Why Tessera as a whole needs the user, already localized: the extension draws a
    /// warning sign beside the panel icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attention: Option<String>,
    /// The panel icon, as raw RGBA pixels of the indicator image size (empty: the theme's icon).
    pub icon_rgba: Vec<u8>,
    /// Whether windows are being organized; the icon is drawn dimmed when not.
    pub organizing: bool,
    pub items: Vec<IndicatorItem>,
}

/// Why an indicator was not drawn.
#[derive(Debug, Error)]
pub enum IndicatorError {
    #[error("the indicator exceeds {limit}: {found}")]
    TooLarge { limit: &'static str, found: usize },
    #[error(
        "the indicator carries an image that is not {INDICATOR_IMAGE_WIDTH}x{INDICATOR_IMAGE_HEIGHT} RGBA"
    )]
    BadImage,
    #[error("the indicator could not be encoded")]
    Encode(#[from] serde_json::Error),
    #[error(transparent)]
    Channel(#[from] ShellChannelError),
}

impl IndicatorPublish {
    /// Checks the limits the extension checks again on receipt, so an oversized menu is a typed
    /// error here and never a refused frame there.
    pub fn validate(&self) -> Result<(), IndicatorError> {
        text(&self.tooltip)?;
        text(&self.button_name)?;
        self.attention.as_deref().map_or(Ok(()), text)?;
        image(&self.icon_rgba)?;
        let mut count = 0;
        items(&self.items, 1, &mut count)
    }
}

fn text(value: &str) -> Result<(), IndicatorError> {
    let found = value.chars().count();
    if found > MAX_INDICATOR_TEXT {
        return Err(IndicatorError::TooLarge {
            limit: "the text length",
            found,
        });
    }
    Ok(())
}

fn image(bytes: &[u8]) -> Result<(), IndicatorError> {
    if !bytes.is_empty() && bytes.len() != INDICATOR_IMAGE_BYTES {
        return Err(IndicatorError::BadImage);
    }
    Ok(())
}

fn items(list: &[IndicatorItem], depth: usize, count: &mut usize) -> Result<(), IndicatorError> {
    if !list.is_empty() && depth > MAX_INDICATOR_DEPTH {
        return Err(IndicatorError::TooLarge {
            limit: "the submenu depth",
            found: depth,
        });
    }
    for item in list {
        *count += 1;
        if *count > MAX_INDICATOR_ITEMS {
            return Err(IndicatorError::TooLarge {
                limit: "the entry count",
                found: *count,
            });
        }
        text(&item.label)?;
        item.shortcut.as_deref().map_or(Ok(()), text)?;
        item.attention.as_deref().map_or(Ok(()), text)?;
        item.accessible_name.as_deref().map_or(Ok(()), text)?;
        image(&item.thumbnail_rgba)?;
        items(&item.children, depth + 1, count)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u32) -> IndicatorItem {
        IndicatorItem {
            id,
            kind: IndicatorKind::Action,
            label: "x".to_owned(),
            enabled: true,
            checked: false,
            shortcut: None,
            thumbnail_rgba: Vec::new(),
            attention: None,
            accessible_name: None,
            children: Vec::new(),
        }
    }

    fn publish(items: Vec<IndicatorItem>) -> IndicatorPublish {
        IndicatorPublish {
            seq: 1,
            button_name: "b".to_owned(),
            tooltip: "t".to_owned(),
            attention: None,
            icon_rgba: Vec::new(),
            organizing: true,
            items,
        }
    }

    #[test]
    fn limits_are_typed_errors() {
        assert!(publish(vec![item(0)]).validate().is_ok());
        let many = (0..=MAX_INDICATOR_ITEMS as u32).map(item).collect();
        assert!(matches!(
            publish(many).validate(),
            Err(IndicatorError::TooLarge { .. })
        ));
        let mut deep = item(0);
        deep.children = vec![{
            let mut child = item(1);
            child.children = vec![item(2)];
            child
        }];
        assert!(matches!(
            publish(vec![deep]).validate(),
            Err(IndicatorError::TooLarge { .. })
        ));
        let mut bad = item(0);
        bad.thumbnail_rgba = vec![0; 7];
        assert!(matches!(
            publish(vec![bad]).validate(),
            Err(IndicatorError::BadImage)
        ));
        let mut good = item(0);
        good.thumbnail_rgba = vec![0; INDICATOR_IMAGE_BYTES];
        assert!(publish(vec![good]).validate().is_ok());
    }
}
