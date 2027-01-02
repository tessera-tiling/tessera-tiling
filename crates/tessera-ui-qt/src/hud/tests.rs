// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::paint::{RectF, Rgba, VectorPainter};
#[test]
fn artwork_qt_hud_uses_neutral_thumbnail() {
    let localizer = Localizer::with_locale("en");
    let notice = tessera_ui::hud::HudNotice::layout_card(LayoutId::Tall, None, None, &localizer);
    let tree = tessera_ui::toolkit::hud::hud(&notice);
    let content = card_content(&tree, &localizer, &DrawnValues::DEFAULT);
    let value: serde_json::Value = serde_json::from_str(&content.json()).unwrap();
    let key = serde_json::from_value(value["artwork"].clone()).unwrap();
    let source = crate::preferences::pictures::sources::lookup(&key).expect("published thumbnail");
    for dark in [false, true] {
        for high_contrast in [false, true] {
            let frame = source
                .artwork(tessera_ui::preview::artwork::PictureContext {
                    dark,
                    high_contrast,
                    size: (72.0, 48.0),
                    playback: tessera_ui::preview::artwork::Playback::Still,
                })
                .expect("thumbnail artwork");
            assert!(frame.paint(72, 48).is_some());
        }
    }
}

#[test]
fn a_layout_gives_one_json_rectangle_per_window() {
    let json = layout_frames_json(&DrawnValues::DEFAULT, LayoutId::Tall);
    assert!(
        json.starts_with(r#"[{"x":"#) && json.ends_with("}]"),
        "{json}"
    );
    assert_eq!(json.matches(r#""w":"#).count(), 4, "{json}");
}

#[test]
fn the_main_pane_is_the_one_highlighted_window() {
    let json = layout_frames_json(&DrawnValues::DEFAULT, LayoutId::Tall);
    assert_eq!(json.matches(r#""main":true"#).count(), 1, "{json}");
    assert!(json.starts_with(r#"[{"x":"#) && json.contains(r#""main":true,"float":false}"#));
}

#[test]
fn floating_windows_are_dashed_and_none_is_the_main_pane() {
    let json = layout_frames_json(&DrawnValues::DEFAULT, LayoutId::Floating);
    let expected = DrawnValues::DEFAULT.thumbnail.floating_max;
    assert_eq!(json.matches(r#""float":true"#).count(), expected, "{json}");
    assert!(!json.contains(r#""main":true"#), "{json}");
}

/// The tiles are the card's own pixels: the thumbnail draws them without measuring anything.
#[test]
fn the_tiles_fit_the_thumbnail_they_are_drawn_in() {
    let json = layout_frames_json(&DrawnValues::DEFAULT, LayoutId::Tall);
    let tiles: Vec<serde_json::Value> =
        serde_json::from_str(&json).expect("the frames are a JSON array");
    let card = DrawnValues::DEFAULT.hud;
    let width = f64::from(card.thumbnail_width);
    let height = f64::from(card.thumbnail_height());
    assert!(!tiles.is_empty(), "{json}");
    for tile in &tiles {
        let x = tile["x"].as_f64().expect("the tile has an x");
        let y = tile["y"].as_f64().expect("the tile has a y");
        let w = tile["w"].as_f64().expect("the tile has a width");
        let h = tile["h"].as_f64().expect("the tile has a height");
        assert!(x >= 0.0 && y >= 0.0, "{json}");
        assert!(x + w <= width && y + h <= height, "{json}");
    }
}

#[test]
fn hud_driver_drives_qt_hud_window_layer() {
    struct NoopTimers;
    impl Timers for NoopTimers {
        fn every(&self, _interval: Duration, _callback: Box<dyn FnMut() -> bool>) {}
        fn register_wake(
            &self,
            _callback: Box<dyn FnMut() -> bool>,
        ) -> Result<(WakeRegistration, WakeTrigger), UiRuntimeError> {
            Err(UiRuntimeError::Unsupported)
        }
        fn once_after(&self, _delay: Duration, _callback: Box<dyn FnOnce()>) {}
    }

    let driver = HudDriver::new(
        QtHudLayer::headless(),
        DrawnValues::DEFAULT.hud,
        Duration::from_millis(300),
    );
    let bounds = Rect::new(40, 20, 260, 80).expect("valid bounds");

    driver.with_layer(|layer| assert!(!layer.is_visible()));

    let appearance = crate::platform::QtEnvironmentAppearance::new(None, None, true, false);
    driver.trigger(bounds, &NoopTimers, &appearance);
    driver.with_layer(|layer| {
        assert!(layer.is_visible());
        assert_eq!(layer.bounds(), Some(bounds));
        assert_eq!(layer.opacity(), 1.0);
    });

    driver.hide();
    driver.with_layer(|layer| assert!(!layer.is_visible()));

    driver.destroy();
    driver.with_layer(|layer| assert!(layer.is_destroyed()));
}

#[test]
fn the_shared_painter_records_ops_headlessly() {
    let mut painter = tessera_ui::toolkit::paint::DisplayListPainter::new();
    painter.save();
    painter.fill_rounded_rect(
        RectF {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 10.0,
        },
        2.0,
        Rgba {
            red: 1,
            green: 2,
            blue: 3,
            alpha: 1.0,
        },
    );
    painter.restore();
    assert_eq!(painter.save_depth(), 0);
    assert_eq!(painter.ops().len(), 3);
}
