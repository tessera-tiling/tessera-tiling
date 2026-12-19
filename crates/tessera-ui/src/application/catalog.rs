// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral application catalog contract for resolving app icons.

/// Raw RGBA8888 icon buffer returned by an [`ApplicationCatalog`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RgbaIcon {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Resolves application icons from the host desktop catalog.
pub trait ApplicationCatalog {
    /// Loads a square RGBA icon at approximately `size` pixels for `app_id`, if available.
    fn load_icon(&self, app_id: &str, size: u32) -> Option<RgbaIcon>;
}

/// Null-object [`ApplicationCatalog`] for sessions without a desktop app catalog.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnsupportedApplicationCatalog;

impl ApplicationCatalog for UnsupportedApplicationCatalog {
    fn load_icon(&self, _app_id: &str, _size: u32) -> Option<RgbaIcon> {
        None
    }
}
