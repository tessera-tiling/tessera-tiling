// SPDX-License-Identifier: GPL-3.0-or-later
//! The one way a Qt test reads a picture: the pixels the item paints, against the core's.

use tessera_ui::thumbnail::Thumbnail;
use tessera_ui_qt::platform::shim::Root;
use tessera_ui_test_support::conformance::compare_artwork_pixels;

/// Compares what the item `object` paints with `expected`, at the size of `expected`.
pub fn paints(root: Root, object: &str, expected: &Thumbnail) -> Result<(), String> {
    let rgba = root
        .item_rgba(object, expected.width as u32, expected.height as u32)
        .ok_or("the item paints nothing")?;
    let actual = Thumbnail {
        width: expected.width,
        height: expected.height,
        rgba,
    };
    compare_artwork_pixels(&actual, expected)
}

/// Waits until `image` shows its still picture. `ready` alone also holds for the moving frame
/// that stays on screen while the still one is prepared.
pub fn settled(root: Root, image: &str) -> bool {
    let reads = |property, value| root.text_of(image, property).as_deref() == Some(value);
    super::until(|| reads("ready", "true") && reads("wakePending", "false"))
}
