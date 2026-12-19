// SPDX-License-Identifier: GPL-3.0-or-later
//! Verification of rendered snapshots for the Adwaita preferences window via
//! `gtk4::WidgetPaintable` and `gtk4::Snapshot` at responsive widths and
//! under light and dark themes (the `x11` live session).

use crate::support;
use crate::support::DISPLAY_PROFILES;
#[path = "../narrow_width/fixture.rs"]
mod fixture;
use crate::support::test_env;

use fixture::open_at;
use std::rc::Rc;

use gtk4::gdk::prelude::PaintableExt;
use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_adwaita::platform::color_scheme::{ColorScheme, local_from};
use tessera_ui_adwaita::platform::loader::Adw;
use tessera_ui_adwaita::runtime::start;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

const HEIGHT: i32 = 600;

use crate::support::{NoPortal, wait_until};

fn session(name: &str) -> (Adw, Rc<dyn GtkLook>, gtk4::Application) {
    gtk4::init().expect("GTK display is available");
    let look = tessera_ui_linux_test_support::adwaita::widget_suite_look()
        .expect("libadwaita look is available");
    look.adw().init().expect("libadwaita initializes");
    let adw = look.adw();
    let app = support::application(format!("app.tesseratiling.AdwPaintable.{name}"));
    (adw, Rc::new(look), app)
}

fn open_drawn(app: &gtk4::Application, look: Rc<dyn GtkLook>) -> gtk4::ApplicationWindow {
    let mut model = support::default_model();
    model.active_tab = tessera_ui::SectionId::Application;
    let window = support::open_preferences(app, look).model(model).open();
    assert!(wait_until(|| window.is_mapped() && window.width() > 0));
    assert!(
        wait_until(|| draws(window.upcast_ref())),
        "the window draws its first frame"
    );
    window
}

/// Waits for the first drawn frame of `window`, then lets the main loop settle and allocate
/// inside it.
fn drawn(window: &gtk4::ApplicationWindow) {
    assert!(
        wait_until(|| draws(window.upcast_ref())),
        "the window draws its first frame"
    );
    for _ in 0..10 {
        glib::MainContext::default().iteration(false);
    }
}

/// Warnings and criticals of Gtk and Adwaita logged while `f` runs, once the event loop has
/// flushed the delayed layout warnings.
fn count_gtk_warnings<R>(f: impl FnOnce() -> R) -> (R, usize) {
    let mark = support::warnings::mark();
    let result = f();
    for _ in 0..10 {
        glib::MainContext::default().iteration(false);
    }
    let count = support::warnings::since(mark)
        .iter()
        .filter(|logged| {
            // GIO's settings backend logs this once per process when it has no session bus
            // (profiles `x11-bare` and `x11`): the first window would carry it, whichever test
            // runs first. It is the library's, not Tessera's layout (see `baseline_warnings.rs`).
            (logged.domain.starts_with("Gtk") || logged.domain.starts_with("Adw"))
                && !logged.message.starts_with("Unable to acquire session bus")
        })
        .count();
    (result, count)
}

/// Whether a snapshot of the widget's paintable holds a render node. The paintable shows the
/// widget's cached render node, which is empty in the first frame after `present` and again after
/// a style change until the next frame redraws it: mapped and sized is not drawn yet.
fn draws(widget: &gtk4::Widget) -> bool {
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(widget)).snapshot(
        &snapshot,
        f64::from(widget.width()),
        f64::from(widget.height()),
    );
    snapshot.to_node().is_some()
}

fn render_snapshot_bytes(widget: &gtk4::Widget, target_width: i32) -> (Vec<u8>, i32, i32, i32) {
    let paintable = gtk4::WidgetPaintable::new(Some(widget));
    let intrinsic_w = paintable.intrinsic_width();
    let height = widget.height().max(HEIGHT);
    let snapshot = gtk4::Snapshot::new();
    paintable.snapshot(&snapshot, f64::from(target_width), f64::from(height));
    let node = snapshot.to_node().expect("the window drew a render node");

    let renderer = widget
        .native()
        .and_then(|native| native.renderer())
        .expect("the window has a renderer");
    let texture = renderer.render_texture(&node, None);
    let (tex_w, tex_h) = (texture.width(), texture.height());
    let stride = usize::try_from(tex_w).expect("positive width") * 4;
    let mut bytes = vec![0; stride * usize::try_from(tex_h).expect("positive height")];
    texture.download(&mut bytes, stride);
    (bytes, tex_w, tex_h, intrinsic_w)
}

fn apply_theme(adw: &Adw, theme: &'static str, scheme: ColorScheme) {
    let source = NoPortal(theme);
    assert_eq!(local_from(&source), scheme, "{theme} resolves");
    start(adw, tessera_ui::color_scheme::SchemeChoice::System, &source).expect("libadwaita starts");
    let manager = adw.style_manager().expect("a style manager");
    let dark = scheme == ColorScheme::Dark;
    assert!(
        wait_until(|| manager.property::<bool>("dark") == dark),
        "{theme}: the style manager is {}",
        if dark { "dark" } else { "light" }
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn paintable_snapshots_at_target_widths_render_without_warnings() {
    if !test_env::require_profile(
        "paintable_snapshots_at_target_widths_render_without_warnings",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("paintable_snapshots_at_target_widths_render_without_warnings")
    {
        return;
    }
    crate::support::synced(|| {
        let preferences = WindowSpec::PREFERENCES;
        for width in [
            preferences.width(),
            preferences.compact_width(),
            preferences.tight_width(),
        ]
        .map(|width| width as i32)
        {
            let ((bytes, tex_w, tex_h, intrinsic_w), warnings) = count_gtk_warnings(|| {
                let opened = open_at(&format!("AdwPaintable.Width{width}"), "en", width, HEIGHT);
                drawn(&opened.window);
                let rendered = render_snapshot_bytes(opened.window.upcast_ref(), width);
                opened.window.destroy();
                rendered
            });

            assert_eq!(
                warnings, 0,
                "rendering preferences window at {width} px produced GTK warnings"
            );
            assert!(
                intrinsic_w > 0,
                "paintable intrinsic width must be positive"
            );
            assert_eq!(
                tex_w, width,
                "rendered texture width does not match target width"
            );
            assert!(tex_h > 0, "rendered texture height is not positive");
            assert!(
                bytes.chunks(4).any(|pixel| pixel != &bytes[..4]),
                "rendered texture at {width} px is one uniform colour: nothing was drawn"
            );
        }
    });
}

/// Widths from 450 to 700 sp straddle the 680 sp compact breakpoint: the sidebar is
/// collapsed at or below it and expanded above it. None may emit GTK or Adwaita warnings.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn intermediate_widths_open_without_warnings_in_both_languages() {
    if !test_env::require_profile(
        "intermediate_widths_open_without_warnings_in_both_languages",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("intermediate_widths_open_without_warnings_in_both_languages")
    {
        return;
    }
    crate::support::synced(|| {
        let mut failures = Vec::new();
        for locale in ["en", "pt-BR"] {
            for width in [450, 520, 600, 640, 680, 700] {
                let ((overlay_w, win_w), warnings) = count_gtk_warnings(|| {
                    let opened =
                        open_at(&format!("AdwPaintable.Mid{width}"), locale, width, HEIGHT);
                    drawn(&opened.window);
                    let overlay_w = opened.window.child().map_or(0, |child| child.width());
                    let win_w = opened.window.width();
                    opened.window.destroy();
                    (overlay_w, win_w)
                });
                if warnings > 0 {
                    failures.push(format!("{locale} {width} px: {warnings} warning(s)"));
                }
                if overlay_w > win_w {
                    failures.push(format!(
                        "{locale} {width} px: AdwToastOverlay width {overlay_w} > window {win_w}"
                    ));
                }
            }
        }
        assert!(
            failures.is_empty(),
            "preferences produced GTK/Adwaita warnings: {failures:?}"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn light_and_dark_themes_produce_distinct_snapshots_and_styles() {
    if !test_env::require_profile(
        "light_and_dark_themes_produce_distinct_snapshots_and_styles",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("light_and_dark_themes_produce_distinct_snapshots_and_styles")
    {
        return;
    }
    crate::support::synced(|| {
        let (adw, look, app) = session("Themes");

        // 1. Light theme (Greybird)
        apply_theme(&adw, "Greybird", ColorScheme::Light);
        let window = open_drawn(&app, look.clone());
        let light_is_dark = adw
            .style_manager()
            .expect("style manager")
            .property::<bool>("dark");
        assert!(!light_is_dark, "style manager indicates light");

        let (light_bytes, light_w, light_h, _) = render_snapshot_bytes(window.upcast_ref(), 800);
        assert!(light_w > 0 && light_h > 0);

        // 2. Dark theme (Greybird-dark)
        apply_theme(&adw, "Greybird-dark", ColorScheme::Dark);
        let dark_is_dark = adw
            .style_manager()
            .expect("style manager")
            .property::<bool>("dark");
        assert!(dark_is_dark, "style manager indicates dark");

        // Wait for relayout/redraw under new dark styling
        assert!(wait_until(|| {
            draws(window.upcast_ref()) && {
                let (current_bytes, _, _, _) = render_snapshot_bytes(window.upcast_ref(), 800);
                current_bytes != light_bytes
            }
        }));

        let (dark_bytes, dark_w, dark_h, _) = render_snapshot_bytes(window.upcast_ref(), 800);
        assert!(dark_w > 0 && dark_h > 0);

        // Assert distinct style state
        assert_ne!(
            light_is_dark, dark_is_dark,
            "style manager dark state must be distinct between light and dark themes"
        );

        // Assert distinct rendered output
        assert_ne!(
            light_bytes, dark_bytes,
            "rendered texture pixels must be distinct between light and dark themes"
        );

        window.destroy();
    });
}
