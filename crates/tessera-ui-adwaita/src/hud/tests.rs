// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD keeps its look when libadwaita initializes: a suite of its own,
//! apart from the row factory's.

use std::ffi::OsStr;

use gtk4::prelude::*;
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice, HudSurface};
use tessera_ui::toolkit::drawn::DrawnValues;

use crate::preferences::widgets::walk;

/// Shows `text` as a plain notice: a finished string, whose tree has no thumbnail.
fn show(hud: &tessera_ui_gtk_toolkit::GtkHud, text: &str) {
    hud.show(&Hud::tree(&HudNotice::told(
        tessera_ui::toolkit::component::Level::Info,
        text.to_owned(),
    )));
}

/// Turns [`hud_look_probe`] on, in the process that
/// [`the_hud_renders_alike_before_and_after_libadwaita_initializes`]
/// starts.
const HUD_PROBE: &str = "TESSERA_HUD_LOOK_PROBE";

/// What the HUD draws: for every widget of its window, the type, the
/// style classes and the measured sizes, then the render nodes of the
/// window (every colour, border, shadow and glyph it paints).
///
/// The colour a container inherits but never paints is left out: only
/// what reaches the screen counts.
fn hud_look(window: &gtk4::Window) -> Vec<String> {
    let mut look = Vec::new();
    walk(window.upcast_ref(), &mut |widget| {
        // GTK hangs a tooltip window on every toplevel the pointer reaches
        // (the virtual display centres its pointer over the centred HUD):
        // its inner widgets measure differently before and after its
        // first tooltip cycle, and it is never part of what the HUD draws.
        if std::iter::successors(Some(widget.clone()), |current| current.parent())
            .any(|current| current.type_().name() == "GtkTooltipWindow")
        {
            return;
        }
        look.push(format!(
            "{} {:?} horizontal={:?} vertical={:?}",
            widget.type_().name(),
            widget.css_classes(),
            widget.measure(gtk4::Orientation::Horizontal, -1),
            widget.measure(gtk4::Orientation::Vertical, -1),
        ));
    });

    let paintable = gtk4::WidgetPaintable::new(Some(window));
    let snapshot = gtk4::Snapshot::new();
    paintable.snapshot(
        &snapshot,
        f64::from(window.width()),
        f64::from(window.height()),
    );
    let nodes = snapshot
        .to_node()
        .expect("the shown HUD draws something")
        .serialize();
    look.push(String::from_utf8_lossy(&nodes).into_owned());

    look
}

/// Initializing libadwaita for the libadwaita look leaves the HUD as it
/// was.
///
/// libadwaita applies its stylesheet to the whole process, and another
/// test of this binary may have initialized it already, so the
/// comparison runs in a fresh process of this binary.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_hud_renders_alike_before_and_after_libadwaita_initializes() {
    if !crate::test_env::require_profile(
        "the_hud_renders_alike_before_and_after_libadwaita_initializes",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    let adwaita_expected = crate::test_support::libadwaita_expected() == Some(true);
    let adwaita_available =
        gtk4::test_synced(|| crate::test_support::widget_suite_look().is_some());
    assert!(
        !adwaita_expected || adwaita_available,
        "libadwaita is expected present but unavailable"
    );
    if !adwaita_available {
        crate::test_support::unrun_without_look(
            "the_hud_renders_alike_before_and_after_libadwaita_initializes",
        );
        return;
    }
    // The child's HUD paints only while no window covers it: the compositor suspends an
    // obscured toplevel and its frame clock stops. Holding the GTK test thread keeps the other
    // tests of this binary from opening a window over it while the child runs.
    let stdout = gtk4::test_synced(|| {
        crate::test_child::run_in_child(
            "hud::tests::hud_look_probe",
            &[(HUD_PROBE, OsStr::new("1"))],
        )
    });
    assert!(
        stdout.contains("the HUD looks the same"),
        "the probe did not run: {stdout}"
    );
}

/// The HUD card is the same in both schemes: flipping the style
/// manager between two announcements leaves the text colour alone.
///
/// The flip sticks on this process (`gtk-interface-color-scheme`), and the next
/// preferences window then cannot shrink through the tight breakpoint, so the
/// comparison runs in a fresh process.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_hud_card_is_the_same_in_both_schemes() {
    if !crate::test_env::require_profile(
        "the_hud_card_is_the_same_in_both_schemes",
        crate::DISPLAY_PROFILES,
    ) {
        return;
    }
    let adwaita_expected = crate::test_support::libadwaita_expected() == Some(true);
    let adwaita_available =
        gtk4::test_synced(|| crate::test_support::widget_suite_look().is_some());
    assert!(
        !adwaita_expected || adwaita_available,
        "libadwaita is expected present but unavailable"
    );
    if !adwaita_available {
        crate::test_support::unrun_without_look("the_hud_card_is_the_same_in_both_schemes");
        return;
    }
    // Hold the GTK thread so no other test of this binary maps a window over the child.
    gtk4::test_synced(|| {
        crate::test_child::run_in_child(
            "hud::tests::hud_scheme_probe",
            &[(HUD_SCHEME, OsStr::new("1"))],
        );
    });
}

/// Turns [`hud_scheme_probe`] on, in the process that
/// [`the_hud_card_is_the_same_in_both_schemes`] starts.
const HUD_SCHEME: &str = "TESSERA_HUD_SCHEME_PROBE";

/// The child of [`the_hud_card_is_the_same_in_both_schemes`].
#[test]
#[ignore = "child of the_hud_card_is_the_same_in_both_schemes; needs TESSERA_HUD_SCHEME_PROBE set"]
fn hud_scheme_probe() {
    if std::env::var_os(HUD_SCHEME).is_none() {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(look) = crate::test_support::widget_suite_look_or_unrun("hud_scheme_probe") else {
            return;
        };
        let manager = look.adw().style_manager().expect("a style manager");
        let value_type = manager
            .find_property("color-scheme")
            .expect("color-scheme")
            .value_type();
        let class = gtk4::glib::EnumClass::with_type(value_type).expect("enum class");
        let force = |nick: &str| {
            let value = class.to_value_by_nick(nick).expect("nick");
            manager.set_property_from_value("color-scheme", &value);
        };
        force("force-light");
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.test.adw_hud_theme")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let hud = tessera_ui_gtk_toolkit::GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            std::time::Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        let card_css = || {
            // The provider of the HUD is the last one the display got
            // at application priority; read the title colour it styles.
            let title = hud
                .window()
                .first_child()
                .and_then(|root| root.first_child())
                .and_then(|card| card.last_child())
                .and_then(|text| text.first_child())
                .and_then(|title| title.first_child());
            title.expect("the HUD card holds the title").color()
        };
        show(&hud, "light");
        let light = card_css();
        force("force-dark");
        show(&hud, "dark");
        let dark = card_css();
        assert_eq!(light, dark, "the HUD changed its look with the scheme");
        assert!(light.red() > 0.99, "the card draws white text");
        hud.destroy();
    });
}

/// Returns once the frame clock has painted the mapped `window` after this call.
///
/// The X server maps and sizes the window asynchronously and GTK draws it, and again
/// after a restyle, from the frame clock: a [`gtk4::WidgetPaintable`] snapshot taken
/// before that paint is empty. The signal waited on is the clock's own `after-paint`.
fn wait_for_paint(window: &gtk4::Window) {
    let context = gtk4::glib::MainContext::default();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let painted = std::rc::Rc::new(std::cell::Cell::new(false));
    let mut connected = None;
    while !painted.get() {
        assert!(
            std::time::Instant::now() < deadline,
            "the HUD never painted: mapped {}, width {}, frame clock watched {}, state {:?}",
            window.is_mapped(),
            window.width(),
            connected.is_some(),
            window
                .surface()
                .and_downcast::<gtk4::gdk::Toplevel>()
                .map(|toplevel| toplevel.state())
        );
        if connected.is_none() && window.is_mapped() && window.width() > 0 {
            let clock = window
                .surface()
                .map(|surface| surface.frame_clock())
                .expect("a mapped window has a surface");
            let flag = painted.clone();
            let id = clock.connect_after_paint(move |_| flag.set(true));
            clock.request_phase(gtk4::gdk::FrameClockPhase::PAINT);
            connected = Some((clock, id));
        }
        context.iteration(false);
    }
    if let Some((clock, id)) = connected {
        clock.disconnect(id);
    }
}

/// Returns once the card's entrance (fade and scale, `HUD_CARD.fade_in_ms`)
/// is over and the settled card painted: a snapshot mid-entrance catches a
/// different opacity on every run.
fn wait_for_settled(window: &gtk4::Window) {
    let context = gtk4::glib::MainContext::default();
    let entrance =
        std::time::Duration::from_millis(u64::from(tessera_ui::hud::HUD_CARD.fade_in_ms) * 2);
    let until = std::time::Instant::now() + entrance;
    while std::time::Instant::now() < until {
        context.iteration(false);
    }
    wait_for_paint(window);
}

/// The child of
/// [`the_hud_renders_alike_before_and_after_libadwaita_initializes`];
/// it does nothing in any other run.
#[test]
#[ignore = "child of the_hud_renders_alike_before_and_after_libadwaita_initializes; needs HUD_PROBE set"]
fn hud_look_probe() {
    if std::env::var_os(HUD_PROBE).is_none() {
        return;
    }

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let adw = crate::test_support::widget_suite_look()
            .expect("the parent found libadwaita")
            .adw();
        let settle = || {
            let context = gtk4::glib::MainContext::default();
            while context.pending() {
                context.iteration(false);
            }
        };
        let settings = gtk4::Settings::default().expect("GTK settings");
        assert_ne!(
            settings.gtk_theme_name().as_deref(),
            Some("Adwaita-empty"),
            "libadwaita is not initialized yet"
        );

        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.test.hud_look_probe")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(None::<&gtk4::gio::Cancellable>)
            .expect("the test application registers");
        let hud = tessera_ui_gtk_toolkit::GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            std::time::Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        // `show` draws nothing until the core names a work area.
        hud.place_within(Rect::new(0, 0, 1280, 720).expect("valid work area"));
        show(&hud, "Tall");
        wait_for_settled(hud.window());
        let before = hud_look(hud.window());

        adw.init().expect("libadwaita initializes");
        settle();
        wait_for_settled(hud.window());
        assert_eq!(
            settings.gtk_theme_name().as_deref(),
            Some("Adwaita-empty"),
            "libadwaita applied its stylesheet to the process"
        );
        let after = hud_look(hud.window());

        assert_eq!(before, after, "the HUD changed with libadwaita");
        println!("the HUD looks the same ({} widgets)", after.len());
        hud.destroy();
    })
}
