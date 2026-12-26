// SPDX-License-Identifier: GPL-3.0-or-later
//! The palette the toolkits paint the preview with, and the "+N" rule that says how many
//! windows a layout thumbnail hides.

use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_ui::preview::{SpacingStyle, build_scene, spacing_windows, visible_windows};
use tessera_ui::toolkit::drawn::DrawnValues;

fn thumbnail(layout: LayoutId, windows: u64) -> Vec<tessera_ui::preview::SpacedWindow> {
    spacing_windows(
        layout,
        windows,
        &LayoutOptions::default(),
        SpacingStyle::uniform(Some(12), 12),
    )
    .expect("the layout engine accepts the request")
}

#[test]
fn the_main_window_is_brand_and_the_others_brand_soft_in_both_themes() {
    let drawn = DrawnValues::DEFAULT;
    for palette in [drawn.light.preview, drawn.dark.preview] {
        assert_eq!(palette.accent.fill, palette.accent.stroke);
        assert_eq!(palette.window.stroke, palette.accent.fill);
        assert_ne!(palette.window.fill, palette.accent.fill);
    }
}

#[test]
fn a_maximized_thumbnail_shows_the_focused_window_and_counts_the_rest() {
    let windows = thumbnail(LayoutId::Maximized, 4);
    let shown = visible_windows(&windows);
    assert_eq!(shown, vec![3], "the window on top is the one that shows");
    assert!(windows[3].accent, "and it is the accent window");
    assert_eq!(windows.len() - shown.len(), 3, "the badge reads +3");
}

#[test]
fn an_arranged_thumbnail_hides_nothing() {
    for layout in [LayoutId::Tall, LayoutId::Wide, LayoutId::Column] {
        let windows = thumbnail(layout, 4);
        assert_eq!(visible_windows(&windows), vec![0, 1, 2, 3], "{layout:?}");
    }
}

#[test]
fn the_thumbnail_and_the_animated_scene_count_the_same_hidden_windows() {
    for layout in [LayoutId::Maximized, LayoutId::Tall, LayoutId::Column] {
        let windows = thumbnail(layout, 4);
        let scene = build_scene(layout, &LayoutOptions::default()).unwrap();
        assert_eq!(
            windows.len() - visible_windows(&windows).len(),
            scene.hidden_windows(),
            "{layout:?}"
        );
    }
}
