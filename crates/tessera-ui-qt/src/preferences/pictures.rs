// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of the preferences pages.
//!
//! The Qt binding of the rich controls: the `data:` URL QML images need, and the neutral
//! states (gallery, rules, diagnostics, About) of `tessera-ui` the bridge drives.

pub mod diagram;
pub(crate) mod sources;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use tessera_core::layout::LayoutId;
use tessera_ui::preview::PreviewColorScheme;

/// Every byte outside RFC 3986 "unreserved" is percent-encoded.
const URL_UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// The `data:` URL of `svg` for a QML `Image.source`. Every byte outside the unreserved set
/// is percent-encoded, so `#` (the colors of the SVG), `%`, quotes and line breaks cannot
/// end or reshape the URL. `""` for no SVG, so a QML `Image` shows nothing instead of
/// loading an empty document.
pub fn svg_data_url(svg: &str) -> String {
    if svg.is_empty() {
        return String::new();
    }
    format!(
        "data:image/svg+xml;utf8,{}",
        utf8_percent_encode(svg, URL_UNRESERVED)
    )
}

/// The `data:` URL of the preview of `layout` with `windows` sample windows, drawn in the dark
/// or the light colors.
pub fn layout_preview_url(
    gallery: &LayoutsGallery,
    layout: LayoutId,
    windows: u64,
    dark: bool,
) -> String {
    svg_data_url(&gallery.render_preview_for(layout, windows, scheme(dark)))
}

/// Like [`layout_preview_url`], with the gap and the screen edges the user set: the big picture
/// of the detail pane.
pub fn layout_detail_preview_url(
    gallery: &LayoutsGallery,
    layout: LayoutId,
    windows: u64,
    dark: bool,
) -> String {
    svg_data_url(&gallery.render_spaced_preview_for(layout, windows, scheme(dark)))
}

fn scheme(dark: bool) -> PreviewColorScheme {
    if dark {
        PreviewColorScheme::Dark
    } else {
        PreviewColorScheme::Light
    }
}

pub use tessera_ui::preferences::{AboutState, DiagnosticsState, LayoutsGallery, RulesState};
