// SPDX-License-Identifier: GPL-3.0-or-later
//! The application icon is the real Tessera icon, never the stand-in glyph.

use std::fs;

use tessera_ui::{APP_NAME, ICON_SVG, WINDOW_ICON_NAME};

/// The earlier stand-in: the line glyph of the Layouts page.
const STAND_IN: &str =
    include_str!("../../assets/icons/app.tesseratiling.Tessera-layouts-symbolic.svg");

fn window_svg() -> String {
    // The runtime directory first: a test binary replayed from an archive on another
    // host must read the guest checkout, not the build host path.
    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string());
    fs::read_to_string(
        std::path::Path::new(&manifest)
            .join("assets/icons")
            .join(format!("{WINDOW_ICON_NAME}.svg")),
    )
    .expect("the window icon asset exists")
}

fn fills(svg: &str) -> Vec<&str> {
    svg.split("fill=\"")
        .skip(1)
        .filter_map(|fill| fill.split_once('"').map(|(colour, _)| colour))
        .collect()
}
#[test]
fn the_application_icon_is_the_tessera_icon() {
    assert!(ICON_SVG.contains(&format!("<title id=\"title\">{APP_NAME}</title>")));
    assert_ne!(
        ICON_SVG, STAND_IN,
        "the stand-in glyph is not the application icon"
    );
}

#[test]
fn the_window_icon_is_the_tessera_mark() {
    let window_svg = window_svg();
    assert_ne!(window_svg, STAND_IN);
    let application_fills = fills(ICON_SVG);
    assert!(
        fills(&window_svg)
            .iter()
            .all(|fill| application_fills.contains(fill))
    );
}
