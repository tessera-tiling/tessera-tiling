// SPDX-License-Identifier: GPL-3.0-or-later
//! WCAG 2.4.7 / 1.4.11: the keyboard focus ring on the button of the selected
//! sidebar section keeps a >= 3:1 contrast against what it is drawn on, in the
//! light and the dark scheme of the GTK look and of the libadwaita look.
//!
//! The selected row is painted twice through `WidgetPaintable` on the window's
//! renderer: once with the visible focus on its button, once with the focus in the
//! search field. Every pixel that differs is ring; the best contrast between a pixel
//! and what it replaced is the contrast of the ring.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test a11y_selected_row_focus_ring`.

use crate::support;

use std::rc::Rc;
use std::time::Duration;

use gtk4::gdk::prelude::PaintableExt;
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::wcag::contrast_ratio;
use tessera_ui_adwaita::platform::color_scheme::{ColorScheme, ColorSchemeSource, local_from};
use tessera_ui_adwaita::runtime::start;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};
use tessera_ui_gtk_toolkit::present_preferences;

use crate::support::{en_localizer, find_typed, find_widget, settle_for, wait_until};

const MIN_RATIO: f64 = 3.0;

struct NoPortal(&'static str);

impl ColorSchemeSource for NoPortal {
    fn portal(&self) -> Option<ColorScheme> {
        None
    }
    fn theme_name(&self) -> String {
        self.0.to_owned()
    }
    fn background(&self) -> Option<[f32; 3]> {
        None
    }
}

fn open(app: &gtk4::Application, look: &dyn GtkLook) -> gtk4::ApplicationWindow {
    let model = PreferencesModel::from_config(Settings::default(), &en_localizer());
    let window = present_preferences(app, look, &model, Rc::new(|_| {}));
    window.set_default_size(1000, 600);
    window.present();
    assert!(wait_until(|| window.is_mapped() && window.width() > 0));
    window
}

/// Straight-alpha sRGB of a premultiplied BGRA pixel.
fn rgb(px: &[u8]) -> [f64; 3] {
    let a = f64::from(px[3]).max(1.0);
    let un = |c: u8| (f64::from(c) * 255.0 / a).min(255.0);
    [un(px[2]), un(px[1]), un(px[0])]
}

/// The pixels of the whole window as its renderer paints them, with the texture they came
/// from. The row is measured in place: a translucent selection pill (libadwaita paints
/// `currentColor` at 10 % alpha) painted alone would read as black or white, not as the
/// sidebar it sits on.
fn paint(window: &gtk4::ApplicationWindow) -> (Vec<u8>, usize, usize, gtk4::gdk::Texture) {
    settle_for(10, Duration::from_millis(10));
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(window)).snapshot(
        &snapshot,
        f64::from(window.width()),
        f64::from(window.height()),
    );
    let node = snapshot.to_node().expect("the window drew a render node");
    let renderer = window
        .native()
        .and_then(|native| native.renderer())
        .expect("the window has a renderer");
    let texture = renderer.render_texture(&node, None);
    let (tw, th) = (
        usize::try_from(texture.width()).unwrap(),
        usize::try_from(texture.height()).unwrap(),
    );
    let stride = tw * 4;
    let mut bytes = vec![0u8; stride * th];
    texture.download(&mut bytes, stride);
    (bytes, tw, th, texture)
}

/// The pixel at (`x`, `y`) of a BGRA buffer `width` pixels wide.
fn at(bytes: &[u8], width: usize, x: usize, y: usize) -> &[u8] {
    let i = (y * width + x) * 4;
    &bytes[i..i + 4]
}

/// The ring is an inset 3px outline, so its band sits on the outer 3px of the row. Its box is
/// what the focus changed around the row (the pixels that differ between the focused and the
/// unfocused paint, within a margin of the row); the samples are the centre of the band on
/// the four straight edges (middle of each side, clear of the corner radius): the ring pixel
/// is measured against the pixel just inside the band, and must differ from the same spot
/// with the focus gone, so no unrelated pixel can pass the check.
/// Returns the weakest of the four ratios; with `TESSERA_CONTRAST_EVIDENCE_DIR` set the
/// two captures of the window are saved as `<label>-focused.png` / `<label>-unfocused.png`.
fn ring_contrast(window: &gtk4::ApplicationWindow, label: &str) -> (f64, [f64; 3]) {
    let root = window.clone().upcast::<gtk4::Widget>();
    let list = find_widget(&root, &|w| {
        w.is::<gtk4::ListBox>() && w.has_css_class("navigation-sidebar")
    })
    .and_downcast::<gtk4::ListBox>()
    .expect("the sidebar list exists");
    let row = list.selected_row().expect("a section is selected");
    // The row is the single focus stop of the section; `button` keeps the name the checks below use.
    let button = row.clone();
    let search = find_typed::<gtk4::SearchEntry>(&root).expect("the sidebar has a search field");

    window.set_focus_visible(true);
    button.grab_focus();
    settle_for(10, Duration::from_millis(10));
    assert!(button.has_visible_focus(), "the button shows its focus");
    let (focused, w, h, focused_texture) = paint(window);
    search.grab_focus();
    settle_for(10, Duration::from_millis(10));
    assert!(!button.has_visible_focus(), "the focus left the button");
    let (unfocused, uw, uh, unfocused_texture) = paint(window);

    assert_eq!((w, h), (uw, uh), "both paints have one size");
    if let Ok(dir) = std::env::var("TESSERA_CONTRAST_EVIDENCE_DIR") {
        let dir = std::path::Path::new(&dir);
        std::fs::create_dir_all(dir).expect("evidence dir");
        let name = label.replace(' ', "-");
        focused_texture
            .save_to_png(dir.join(format!("{name}-focused.png")))
            .expect("save focused");
        unfocused_texture
            .save_to_png(dir.join(format!("{name}-unfocused.png")))
            .expect("save unfocused");
    }

    // The row, with 8 px around it for the outline: the search field's own change stays out.
    let bounds = row
        .compute_bounds(window)
        .expect("the row has bounds in the window");
    let around = |v: f32, size: f32, limit: usize| {
        (
            (v - 8.0).max(0.0) as usize,
            ((v + size + 8.0) as usize).min(limit),
        )
    };
    let (rx0, rx1) = around(bounds.x(), bounds.width(), w);
    let (ry0, ry1) = around(bounds.y(), bounds.height(), h);
    let changed: Vec<(usize, usize)> = (ry0..ry1)
        .flat_map(|y| (rx0..rx1).map(move |x| (x, y)))
        .filter(|&(x, y)| at(&focused, w, x, y) != at(&unfocused, w, x, y))
        .collect();
    assert!(
        !changed.is_empty(),
        "the focus drew nothing around the row: the measure proves nothing"
    );
    let x0 = changed.iter().map(|p| p.0).min().unwrap();
    let x1 = changed.iter().map(|p| p.0).max().unwrap();
    let y0 = changed.iter().map(|p| p.1).min().unwrap();
    let y1 = changed.iter().map(|p| p.1).max().unwrap();

    // (side, ring pixel, adjacent background): the background is the pixel just inside the
    // 3px band in the focused paint (the left side's replaced pixel is the selection bar,
    // which the ring overlays, so the inner neighbour is the honest background there).
    let (mx, my) = ((x0 + x1) / 2, (y0 + y1) / 2);
    let samples = [
        ("top", (mx, y0 + 1), (mx, y0 + 5)),
        ("bottom", (mx, y1 - 1), (mx, y1 - 5)),
        ("left", (x0 + 1, my), (x0 + 5, my)),
        ("right", (x1 - 1, my), (x1 - 5, my)),
    ];
    let mut worst = f64::INFINITY;
    let mut ring_color = [0.0; 3];
    for (side, (x, y), (bx, by)) in samples {
        let (ring, bg) = (at(&focused, w, x, y), at(&focused, w, bx, by));
        assert!(
            at(&unfocused, w, x, y) != ring,
            "the focus drew nothing on the {side} edge: the measure proves nothing"
        );
        let ratio = contrast_ratio(rgb(ring), rgb(bg));
        eprintln!(
            "{label}: {side} edge ring {:?} on {:?} = {ratio:.2}:1",
            rgb(ring),
            rgb(bg)
        );
        worst = worst.min(ratio);
        ring_color = rgb(ring);
    }
    (worst, ring_color)
}

fn app(name: &str) -> gtk4::Application {
    support::application(format!("app.tesseratiling.test.FocusRing.{name}"))
}

/// Measures the ring once the scheme has settled; a ring below the minimum is added to
/// `weak`, so one run reports every look.
fn check(label: &str, window: &gtk4::ApplicationWindow, weak: &mut Vec<String>) {
    settle_for(20, Duration::from_millis(10));
    let (ratio, ring) = ring_contrast(window, label);
    eprintln!("{label}: focus ring = {ratio:.2}:1 {ring:?}");
    if ratio < MIN_RATIO {
        weak.push(format!("{label} {ratio:.2}:1"));
    }
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn adwaita_sidebar_focus_matches_beta_window() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display");
        let look = tessera_ui_linux_test_support::adwaita::widget_suite_look().expect("libadwaita");
        start(
            &look.adw(),
            tessera_ui::color_scheme::SchemeChoice::System,
            &NoPortal("Greybird"),
        )
        .expect("libadwaita starts");
        let app = app("NativeReference");
        let owner = open(&app, &look);
        fn capture(app: &gtk4::Application, reference: bool) -> Vec<u8> {
            let window = gtk4::ApplicationWindow::builder()
                .application(app)
                .default_width(360)
                .default_height(180)
                .build();
            let sidebar = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            window.add_css_class("tessera-preferences");
            window.add_css_class("tessera-adw");
            sidebar.add_css_class("tessera-sidebar");
            let provider = gtk4::CssProvider::new();
            let display = gtk4::gdk::Display::default().expect("display");
            if reference {
                window.add_css_class("beta-reference");
                let color = tessera_ui::accent::to_hex(
                    tessera_ui::accent::accent_in_force(false).expect("system accent"),
                );
                provider.load_from_string(&format!("window.beta-reference .tessera-sidebar .navigation-sidebar row:focus-visible {{ outline: 3px solid {color}; outline-offset: -3px; }}"));
                gtk4::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 4,
                );
            }
            let list = gtk4::ListBox::new();
            list.add_css_class("navigation-sidebar");
            let row = gtk4::ListBoxRow::new();
            row.set_size_request(300, 50);
            row.set_child(Some(&gtk4::Label::new(Some("Section"))));
            list.append(&row);
            list.select_row(Some(&row));
            let other = gtk4::Button::with_label("Other");
            sidebar.append(&list);
            sidebar.append(&other);
            window.set_child(Some(&sidebar));
            window.present();
            assert!(wait_until(|| window.is_mapped() && window.is_active()));
            window.set_focus_visible(true);
            other.grab_focus();
            let (before, w, _, _) = paint(&window);
            row.grab_focus();
            assert!(wait_until(|| row.has_visible_focus()));
            let (after, _, _, _) = paint(&window);
            let bounds = row.compute_bounds(&window).expect("row bounds");
            let x = (bounds.x() + bounds.width() / 2.0) as usize;
            let y = bounds.y() as usize;
            let samples: Vec<_> = (0..2)
                .flat_map(|dy| {
                    let i = ((y + dy) * w + x) * 4;
                    (0..3).map(move |c| i + c)
                })
                .collect();
            assert!(
                samples.iter().any(|&i| after[i] != before[i]),
                "focus must paint on the row edge"
            );
            let pixels = samples.iter().map(|&i| after[i]).collect();
            if reference {
                gtk4::style_context_remove_provider_for_display(&display, &provider);
            }
            window.destroy();
            pixels
        }
        tessera_ui::accent::report_system_accent([53, 132, 228]);
        for accent in [None, Some([16, 124, 16])] {
            tessera_ui::plugin::notify_accent(accent);
            let beta = capture(&app, true);
            let actual = capture(&app, false);
            assert_eq!(actual, beta, "sidebar focus must match beta for {accent:?}");
        }
        tessera_ui::plugin::notify_accent(None);
        owner.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_focus_ring_on_the_selected_section_button_is_visible_in_every_look() {
    if !crate::support::test_env::require_profile(
        "the_focus_ring_on_the_selected_section_button_is_visible_in_every_look",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let mut weak = Vec::new();

        let gtk_app = app("Gtk");
        let window = open(&gtk_app, &PlainLook);
        for dark in [false, true] {
            settings.set_gtk_application_prefer_dark_theme(dark);
            // libadwaita, once started, ignores prefer-dark: the GTK step sets its theme again.
            if let Some(look) = tessera_ui_linux_test_support::adwaita::widget_suite_look() {
                let theme = if dark { "Greybird-dark" } else { "Greybird" };
                start(
                    &look.adw(),
                    tessera_ui::color_scheme::SchemeChoice::System,
                    &NoPortal(theme),
                )
                .expect("libadwaita starts");
            }
            let label = if dark { "gtk dark" } else { "gtk light" };
            check(label, &window, &mut weak);
        }
        settings.set_gtk_application_prefer_dark_theme(false);
        window.destroy();

        if let Some(look) = tessera_ui_linux_test_support::adwaita::widget_suite_look() {
            let adw = look.adw();
            let apply = |theme: &'static str, scheme: ColorScheme| {
                let source = NoPortal(theme);
                assert_eq!(local_from(&source), scheme, "{theme} resolves");
                start(
                    &adw,
                    tessera_ui::color_scheme::SchemeChoice::System,
                    &source,
                )
                .expect("libadwaita starts");
                let manager = adw.style_manager().expect("a style manager");
                assert!(wait_until(
                    || manager.property::<bool>("dark") == (scheme == ColorScheme::Dark)
                ));
            };
            apply("Greybird", ColorScheme::Light);
            let adw_app = app("Adwaita");
            let window = open(&adw_app, &look);
            for (theme, scheme) in [
                ("Greybird", ColorScheme::Light),
                ("Greybird-dark", ColorScheme::Dark),
            ]
            .into_iter()
            {
                apply(theme, scheme);
                let label = format!("adwaita {theme}");
                check(&label, &window, &mut weak);
            }
            window.destroy();
        } else {
            assert!(
                std::env::var_os("TESSERA_REQUIRE_ADWAITA").is_none(),
                "TESSERA_REQUIRE_ADWAITA is set but the libadwaita look is missing"
            );
        }
        assert!(
            weak.is_empty(),
            "the focus ring on the selected section button is below {MIN_RATIO}:1: {weak:?}"
        );
    });
}
