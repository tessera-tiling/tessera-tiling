// SPDX-License-Identifier: GPL-3.0-or-later
//! The QML half: a window (or the HUD) is built with `tessera_ui_test_support::test_support::DRAWN_PROBE`, and the
//! live QML item of each drawing kind is read back through its own property (`root.number`);
//! it must show the probe value, never the default. The expected number comes from `PROBE`, the
//! read one from the item, so a QML that keeps a value of its own cannot pass.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use tessera_core::layout::LayoutId;
use tessera_ui::SectionId;
use tessera_ui::preview::PaletteRole;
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

/// Either scheme's colour: the window draws in the scheme Kirigami reports.
fn is_one_of(read: &str, light: String, dark: String, what: &str) {
    assert!(
        read.eq_ignore_ascii_case(&light) || read.eq_ignore_ascii_case(&dark),
        "{what}: the item reads {read}, the probe says {light} (light) or {dark} (dark)"
    );
}

crate::support::qt_tests! {
    /// HUD card: radius, thumbnail width and fade-in time, from a card built with the probe.
    fn the_hud_card_draws_the_probe_values() {
        let (probe, default) = (tessera_ui_test_support::test_support::DRAWN_PROBE.hud, DrawnValues::DEFAULT.hud);
        let root = load(HUD_URL, &tessera_ui_test_support::test_support::DRAWN_PROBE).expect("the HUD loads");
        let content = CardContent {
            title: "Main on left".to_owned(),
            detail: "Work".to_owned(),
            summary: String::new(),
            frames: layout_frames_json(&tessera_ui_test_support::test_support::DRAWN_PROBE, LayoutId::Tall),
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
        is_probe(
            root.number("fadeIn", "duration"),
            f64::from(probe.fade_in_ms),
            f64::from(default.fade_in_ms),
            "hud fade-in",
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

    /// Preview: the picture of the margins on the Spacing page. The item draws the area at a
    /// scale of its own width, so each length is read divided by that scale.
    fn the_spacing_preview_draws_the_probe_values() {
        let (probe, default) = (tessera_ui_test_support::test_support::DRAWN_PROBE, DrawnValues::DEFAULT);
        let open = probed();
        open.show(SectionId::Spacing);
        let canvas = "appearance-spacing-canvas";
        // What the core draws for the picture, with the probe's values and with the default's: the item
        // draws the first one at the scale of its own width.
        let plan = |drawn: &DrawnValues| {
            use tessera_ui::preferences::pages::previews::{picture_plan_settled, spacing_of, spacing_preview};
            use tessera_ui::toolkit::id::{NodeId, Surface};
            use tessera_ui::view_model::UiModel;
            let spacing = spacing_of(&UiModel::for_locale("en").preferences);
            // The node is the page's, built with the default values; the bridge plans it with the window's.
            let node = spacing_preview(&NodeId::root(Surface::Preferences), spacing, &DrawnValues::DEFAULT);
            let frame = node.preview.expect("the node declares its picture");
            let (cap, height) = tessera_ui::preview::extent(&frame, drawn);
            picture_plan_settled(&frame, drawn, cap, height).unwrap_or_else(|| panic!("no plan: {cap}x{height} {frame:?}"))
        };
        let (probed_plan, default_plan) = (plan(&probe), plan(&default));
        let (screen, other) = (
            probed_plan.screen.expect("the picture has a frame"),
            default_plan.screen.expect("the picture has a frame"),
        );
        let scale = open.number(canvas, "width") / screen.frame.rect.width;
        is_probe(
            open.number(canvas, "radius") / scale,
            screen.frame.radius,
            other.frame.radius,
            "preview canvas radius",
        );
        let (window, other_window) = (&probed_plan.windows[0], &default_plan.windows[0]);
        is_probe(
            open.number("appearance-spacing-window-0", "radius") / (scale * probed_plan.fit.scale),
            window.body.radius,
            other_window.body.radius,
            "preview window radius",
        );
        let (strip, other_strip) = (screen.strip.expect("the bar shows"), other.strip.expect("the bar shows"));
        is_probe(
            open.number("appearance-spacing-bar", "height") / scale,
            strip.shape.rect.height,
            other_strip.shape.rect.height,
            "preview panel bar",
        );
        // The frame is a gradient (the core's `screen_plan`), so its colour is the palette's role
        // that the first window takes.
        let (light, dark) = (&probe.light.preview, &probe.dark.preview);
        let fill = |colors: &tessera_ui::preview::PreviewPalette| match probed_plan.windows[0].fill {
            PaletteRole::AccentFill => colors.accent.fill.hex(),
            _ => colors.window.fill.hex(),
        };
        is_one_of(
            &open.text("appearance-spacing-window-0", "color"),
            fill(light),
            fill(dark),
            "preview window colour",
        );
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
