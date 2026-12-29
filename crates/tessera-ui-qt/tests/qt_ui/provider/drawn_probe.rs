// SPDX-License-Identifier: GPL-3.0-or-later
//! The QML half: a window (or the HUD) is built with `tessera_ui_test_support::test_support::DRAWN_PROBE`, and the
//! live QML item of each drawing kind is read back through its own property (`root.number`);
//! it must show the probe value, never the default. The expected number comes from `PROBE`, the
//! read one from the item, so a QML that keeps a value of its own cannot pass.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use tessera_core::layout::LayoutId;
use tessera_ui::SectionId;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::hud::{CardContent, HUD_URL, layout_frames_json, load};

/// The window of every page test: realized with the probe values.
fn probed() -> OpenWindow {
    OpenWindow::builder()
        .drawn(tessera_ui_test_support::test_support::DRAWN_PROBE)
        .open()
}

/// `read` is the probe's `value`, and the probe differs from the default `other` there (a probe
/// equal to the default would prove nothing).
fn is_probe(read: f64, value: f64, other: f64, what: &str) {
    assert!(
        (value - other).abs() > f64::EPSILON,
        "{what}: the probe {value} equals the default"
    );
    assert!(
        (read - value).abs() < 0.51,
        "{what}: the item reads {read}, the probe says {value} (the default says {other})"
    );
}

crate::support::qt_tests! {
    /// HUD card: radius and thumbnail width, from a card built with the probe.
    fn the_hud_card_draws_the_probe_values() {
        let (probe, default) = (tessera_ui_test_support::test_support::DRAWN_PROBE.hud, DrawnValues::DEFAULT.hud);
        let root = support::track(load(HUD_URL, &tessera_ui_test_support::test_support::DRAWN_PROBE)).expect("the HUD loads");
        let content = CardContent {
            title: "Main on left".to_owned(),
            detail: "Work".to_owned(),
            summary: String::new(),
            frames: layout_frames_json(&tessera_ui_test_support::test_support::DRAWN_PROBE, LayoutId::Tall),
            ..CardContent::default()
        }
        .json();
        assert!(root.invoke_text("present", &content, 5000));
        support::settle();
        is_probe(root.number("card", "radius"), f64::from(probe.radius), f64::from(default.radius), "hud radius");
        is_probe(
            root.number("thumbnail", "width"),
            f64::from(probe.thumbnail_width),
            f64::from(default.thumbnail_width),
            "hud thumbnail width",
        );
    }

    /// Card: the identity card of the About page, radius and border.
    fn the_about_card_draws_the_probe_values() {
        let (probe, default) = (tessera_ui_test_support::test_support::DRAWN_PROBE.card, DrawnValues::DEFAULT.card);
        let open = probed();
        open.show(SectionId::About);
        is_probe(
            open.number("about-identity-card", "radius"),
            f64::from(probe.radius),
            f64::from(default.radius),
            "card radius",
        );
        is_probe(
            open.number("about-identity-card", "borderWidth"),
            f64::from(probe.border_width),
            f64::from(default.border_width),
            "card border",
        );
    }

    /// Custom drawing values reach the spacing picture shown by Qt.
    fn the_spacing_preview_draws_the_probe_values() {
        use tessera_ui::preferences::pages::previews::{spacing_of, spacing_preview};
        use tessera_ui::preview::artwork::Playback;
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::view_model::UiModel;
        let open = probed();
        open.show(SectionId::Spacing);
        let image = "appearance-spacing-artwork";
        assert!(open.root.set_text(image, "reducedMotion", "true"));
        assert!(support::until(|| open.root.text_of(image, "ready").as_deref() == Some("true")));
        let drawn = open.app().drawn();
        let dark = open.text(image, "dark") == "true";
        let node = spacing_preview(&NodeId::root(Surface::Preferences), spacing_of(&UiModel::for_locale("en").preferences), &DrawnValues::DEFAULT);
        let frame = node.preview.unwrap();
        let (cap, tall) = tessera_ui::preview::extent(&frame, &drawn);
        let expected = frame.artwork(&drawn, dark, false, cap, tall, Playback::Still).unwrap();
        let default = frame.artwork(&DrawnValues::DEFAULT, dark, false, cap, tall, Playback::Still).unwrap();
        let width = open.number(image, "width").round() as u32;
        let height = open.number(image, "height").round() as u32;
        let expected = expected.raster(width, height).unwrap();
        assert!(expected.rgba != default.raster(width, height).unwrap().rgba);
        for (x, y) in [(0.25, 0.25), (0.5, 0.25), (0.75, 0.25), (0.25, 0.75), (0.5, 0.75), (0.75, 0.75)] {
            let px = (x * f64::from(width)) as usize;
            let py = (y * f64::from(height)) as usize;
            let rgba = &expected.rgba[(py * expected.width + px) * 4..][..4];
            let alpha = u16::from(rgba[3]);
            let want = [rgba[3], (u16::from(rgba[0]) * alpha / 255) as u8, (u16::from(rgba[1]) * alpha / 255) as u8, (u16::from(rgba[2]) * alpha / 255) as u8];
            let got = open.root.item_pixel(image, px as f64, py as f64).expect("spacing artwork paints");
            assert!((0..4).all(|i| got[i].abs_diff(want[i]) <= 12), "({px}, {py}): {got:?} != {want:?}");
        }
    }

    /// Diagram: the picture beside a Mouse switch, its grid and its strokes.
    fn the_row_diagram_draws_the_probe_values() {
        let (probe, default) = (tessera_ui_test_support::test_support::DRAWN_PROBE.diagram, DrawnValues::DEFAULT.diagram);
        let open = probed();
        open.show(SectionId::Mouse);
        let diagram = format!("{}-diagram", open.row("general.pointer-warp"));
        let diagram = diagram.as_str();
        // The column's width is the core's, not a drawn value: the probe does not move it.
        assert_eq!(
            open.text(diagram, "width"),
            tessera_ui::preferences::diagram::DiagramGeometry::ROW_COLUMN_WIDTH.to_string(),
            "diagram grid width"
        );
        is_probe(
            open.number(diagram, "height"),
            f64::from(probe.height),
            f64::from(default.height),
            "diagram grid height",
        );
        let shapes: serde_json::Value =
            serde_json::from_str(&open.text(diagram, "shapes")).expect("the diagram shapes are JSON");
        let frame = shapes["light"]
            .as_array()
            .and_then(|ops| ops.iter().find(|op| op["o"] == "stroke"))
            .expect("the picture strokes a window");
        // The core paints in pixels: the grid values times the fit of the grid in the column.
        let painted = |values: tessera_ui::toolkit::drawn::DiagramValues| {
            let fit = tessera_ui::preferences::diagram::DiagramFit::of(
                f64::from(tessera_ui::preferences::diagram::DiagramGeometry::ROW_COLUMN_WIDTH),
                f64::from(values.height),
            );
            (fit.length(values.stroke), fit.length(values.frame_radius))
        };
        let (probe_stroke, probe_radius) = painted(probe);
        let (default_stroke, default_radius) = painted(default);
        is_probe(
            frame["lw"].as_f64().expect("the window has a stroke width"),
            probe_stroke,
            default_stroke,
            "diagram stroke",
        );
        is_probe(
            frame["r"].as_f64().expect("the window has a radius"),
            probe_radius,
            default_radius,
            "diagram frame radius",
        );
    }
}
