// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt window across both appearances and both widths: the gallery grid, the license fold
//! and the verdict of the rules test keep the geometry and the role the core gives them.

use super::common::gallery_model;
use super::common::{Rules, Scheme, floating_model, opening};
use super::gallery_bounds::assert_gallery_bounds;
use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use tessera_ui::SectionId;
use tessera_ui::preferences::OpenWindows;
use tessera_ui_qt::platform::shim;

/// `(window width, compact)`: wide and narrow, either side of the compact breakpoint.
const WIDE: &str = "960";
const NARROW: &str = "430";
const WIDTHS: [(&str, bool); 2] = [(WIDE, false), (NARROW, true)];

fn resize(open: &OpenWindow, width: &str) {
    assert!(open.root.set_text("preferences", "fixedWidth", width));
    assert!(open.root.set_text("preferences", "compactWidth", "680"));
    assert!(open.root.set_text("preferences", "openHeight", "780"));
    support::settle();
}

/// Opening the license fold leaves the header where it was and puts the summary below it.
fn license_fold(scheme: Scheme, width: &str) {
    let what = format!("{scheme:?} {width}");
    let open = OpenWindow::open();
    let _theme = scheme.pin();
    resize(&open, width);
    open.choose(SectionId::About);
    support::settle();
    let n = |o: &str, p: &str| open.text(o, p).parse::<f64>().unwrap();
    let header = (n("about-identity", "y"), n("about-identity", "height"));
    open.click("about-license-toggle", "the license fold cannot be opened");
    assert_eq!(
        open.text("about-license-summary", "visible"),
        "true",
        "{what}"
    );
    assert_eq!(
        (n("about-identity", "y"), n("about-identity", "height")),
        header,
        "{what}: the header moved when the fold opened"
    );
    // The summary sits inside the fold, so the fold sitting under the header puts it there.
    assert!(
        support::until(|| open.about_top("about-license-toggle") >= header.0 + header.1 - 0.5),
        "{what}: the fold is not below the header"
    );
}

/// The verdict of a window the rules float carries the core's success role, drawn alike.
fn verdict_success_role(scheme: Scheme, width: &str) {
    let what = format!("{scheme:?} {width}");
    let open = OpenWindow::builder()
        .locale("en")
        .model(floating_model(&["org.mozilla.firefox"]))
        .windows(OpenWindows::Listed(vec![opening(
            "org.mozilla.firefox",
            "navigator",
            Some("Mozilla Firefox"),
        )]))
        .open();
    let _theme = scheme.pin();
    resize(&open, width);
    open.show(SectionId::Rules);
    let page = Rules {
        state: open.state,
        root: open.root,
        sent: open.sent,
        held: open.held,
    };
    assert!(
        support::until(|| page.node("/test/verdict").is_some()),
        "{what}: no verdict"
    );
    let verdict = page.node("/test/verdict").unwrap();
    assert_eq!(verdict["levelColor"].as_str(), Some("success"), "{what}");
    assert_ne!(
        page.text("rules-verdict-fill", "color"),
        page.text("rules-verdict-glyph", "color"),
        "{what}: the verdict box is the accent-soft fill; its success colour is on the glyph"
    );
}

crate::support::qt_tests! {
    /// The gallery grid stays inside the panel in each appearance at each width.
    fn the_gallery_grid_holds_in_both_appearances_and_widths() {
        let model = gallery_model();
        let cards: Vec<String> = model
            .layouts
            .active_cycle
            .iter()
            .map(|id| format!("layout-card-{}", id.key()))
            .collect();
        // One window for every case: the panels of each window shown claim the process-wide
        // `Ui.host` whenever the bus refreshes them, so an earlier window would decide `compact`.
        let open = OpenWindow::builder().locale("pt-BR").model(gallery_model()).open();
        for scheme in Scheme::BOTH {
            let _theme = scheme.pin();
            for (width, compact) in WIDTHS {
                resize(&open, width);
                open.show(SectionId::Layouts);
                assert_gallery_bounds(&open, &cards, compact, &format!("{scheme:?} {width}"));
            }
        }
    }

    fn license_fold_light_wide() { license_fold(Scheme::Light, WIDE); }
    fn license_fold_light_narrow() { license_fold(Scheme::Light, NARROW); }
    fn license_fold_dark_wide() { license_fold(Scheme::Dark, WIDE); }
    fn license_fold_dark_narrow() { license_fold(Scheme::Dark, NARROW); }

    fn verdict_success_role_light_wide() { verdict_success_role(Scheme::Light, WIDE); }
    fn verdict_success_role_light_narrow() { verdict_success_role(Scheme::Light, NARROW); }
    fn verdict_success_role_dark_wide() { verdict_success_role(Scheme::Dark, WIDE); }
    fn verdict_success_role_dark_narrow() { verdict_success_role(Scheme::Dark, NARROW); }

    /// The platform theme publishing another accent reaches the previews and diagrams the core
    /// draws: a window opened after it reads that accent, and its diagram strokes it. (The accent
    /// is a rotation of the one in force, so no colour is named here; the window already open is
    /// followed in `tests/runtime/accent.rs`, which runs the application's own runtime.)
    fn a_window_reopened_in_the_process_reads_the_accent_the_theme_publishes() {
        use tessera_ui::preferences::diagram::stroke_color;
        use tessera_ui::preview::PreviewColor;

        let (red, green, blue) = shim::highlight();
        let rotated = (green, blue, red);
        assert_ne!((red, green, blue), rotated, "the theme accent is not grey");
        let _pinned = support::fixtures::PinnedAccent::new(rotated);
        let drawn = support::fixtures::themed_drawn();
        let stroke = stroke_color(&drawn, false);
        assert_eq!(stroke, PreviewColor(rotated.0, rotated.1, rotated.2), "the core strokes the accent");
        let reopened = OpenWindow::builder().drawn(drawn).open();
        assert_eq!(reopened.text("sidebar", "accent").to_lowercase(), stroke.hex(), "the window reads it");
        reopened.show(SectionId::Mouse);
        let diagram = format!("{}-diagram", reopened.row("mouse.swaps-windows"));
        let model: serde_json::Value =
            serde_json::from_str(&reopened.text(&diagram, "shapes")).expect("the picture is JSON");
        let expected: serde_json::Value = serde_json::from_str(
            &tessera_ui_qt::preferences::pictures::diagram::shapes_json(
                &drawn,
                &tessera_ui::preferences::diagram::RowDiagram::SwapOnDrag.geometry(),
            ),
        ).expect("the core picture is JSON");
        assert_eq!(model["artwork"], expected["artwork"], "the diagram follows the published accent");
        let image = format!("{diagram}-artwork");
        assert!(support::until(|| reopened.root.text_of(&image, "status").as_deref() == Some("Ready")), "the diagram loads");
    }
}
