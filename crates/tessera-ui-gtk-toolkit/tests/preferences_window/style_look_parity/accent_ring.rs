// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// Forces the GTK scheme, as the desktop portal does, so the pixel checks below do not depend on
/// the scheme of the session they run in.
fn force_scheme(dark: bool) {
    let settings = gtk4::Settings::default().expect("settings");
    if let Some(property) = settings.find_property("gtk-interface-color-scheme") {
        let value = gtk4::glib::EnumClass::with_type(property.value_type())
            .unwrap()
            .to_value(if dark { 2 } else { 3 })
            .expect("enum value");
        settings.set_property_from_value("gtk-interface-color-scheme", &value);
    } else {
        settings.set_gtk_application_prefer_dark_theme(dark);
    }
}

/// The focus role resolved by the core in the current scheme.
fn focus(dark: bool) -> PreviewColor {
    let [r, g, b] = tessera_ui::toolkit::focus_ring::color(dark);
    PreviewColor(r, g, b)
}

/// The accent of each look. The plain look paints its own brand token on the switch that is on,
/// the focused row and the ring of the current card. The look that leaves the accent to its
/// provider paints none of them in the brand.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_look_takes_the_accent_it_declares() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        install_theme_colors();
        force_scheme(false);
        for (name, look) in looks() {
            let win = open(&format!("accent.{name}"), look);
            let accent = brand(win.window.has_css_class("tessera-dark"));
            let root = win.window.upcast_ref::<gtk4::Widget>();
            let sidebar_box = find_widget(root, &|widget| widget.has_css_class("tessera-sidebar"))
                .expect("the window has its sidebar")
                .downcast::<gtk4::Box>()
                .expect("a box");

            let list = sidebar(root);
            let rows = sidebar_rows(&list);
            let row = rows[0].clone();
            row.grab_focus();
            win.window.set_focus_visible(true);
            settle_frames(&win.window);
            assert!(row.has_visible_focus(), "the focused row shows its ring");
            let (ring, ring_width, ring_height) = paint("the focused row", &win.window, &row);
            let brand_ring = any_pixel_near(&ring, accent, 6);
            let focus_ring =
                any_pixel_near(&ring, focus(win.window.has_css_class("tessera-dark")), 6);

            let switch = gtk4::Switch::new();
            switch.set_active(true);
            sidebar_box.append(&switch);
            settle_frames(&win.window);
            let (toggle, toggle_width, toggle_height) = paint("the switch", &win.window, &switch);
            let brand_switch = any_pixel_near(&toggle, accent, 6);

            let frame = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            frame.set_size_request(120, 60);
            let card = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            card.add_css_class("tessera-area-current");
            card.set_size_request(80, 40);
            // The ring of the current card shows on keyboard focus only.
            card.set_focusable(true);
            frame.append(&card);
            sidebar_box.append(&frame);
            settle_frames(&win.window);
            win.window.set_focus_visible(true);
            card.grab_focus();
            settle_frames(&win.window);
            let (ringed, ringed_width, ringed_height) =
                paint("the current card", &win.window, &frame);
            let brand_card = any_pixel_near(&ringed, accent, 6);

            match name {
                "plain" => {
                    assert!(
                        focus_ring,
                        "the plain look rings a focused row with its text-safe focus token {:?}; middle row {:?}; size {ring_width}x{ring_height}",
                        focus(win.window.has_css_class("tessera-dark")),
                        (0..ring_width.min(24))
                            .map(|x| pixel_rgb(&ring, ring_width, x, ring_height / 2))
                            .collect::<Vec<_>>()
                    );
                    assert!(
                        !brand_switch && any_pixel_near(&toggle, control_accent(), 6),
                        "the plain look tints the switch with the accent the controls take, never \
                         its brand {accent:?}; control {:?}, system {:?}, raw {:?}, in force {:?}, \
                         scale {}, bounds {:?}, size {toggle_width}x{toggle_height}, pixels {:?}",
                        control_accent(),
                        system_accent(),
                        tessera_ui::accent::raw_accent_in_force(false),
                        tessera_ui::accent::accent_in_force(false),
                        switch.scale_factor(),
                        switch.compute_bounds(&win.window),
                        (0..toggle_width)
                            .map(|x| pixel_rgb(&toggle, toggle_width, x, toggle_height / 2))
                            .collect::<Vec<_>>()
                    );
                    assert!(
                        !brand_card && any_pixel_near(&ringed, control_accent(), 6),
                        "the plain look rings the current card with the accent the controls take \
                         {:?}, never its brand {accent:?}; raw {:?}, card {:?} in its frame, \
                         middle column {:?}",
                        control_accent(),
                        tessera_ui::accent::raw_accent_in_force(false),
                        card.compute_bounds(&frame),
                        (0..ringed_height)
                            .map(|y| pixel_rgb(&ringed, ringed_width, ringed_width / 2, y))
                            .collect::<Vec<_>>()
                    );
                }
                _ => {
                    assert!(
                        !brand_ring,
                        "the system-accent look leaves the row ring to the system"
                    );
                    assert!(
                        !brand_switch && any_pixel_near(&toggle, control_accent(), 6),
                        "the system-accent look leaves the switch to the system"
                    );
                    assert!(
                        !brand_card,
                        "the system-accent look leaves the card ring to the system"
                    );
                }
            }
        }
    });
}

/// The system accent the theme defines (`@accent_bg_color`): the ring the look that leaves the
/// accent to its provider paints with.
fn system_accent() -> PreviewColor {
    PreviewColor(210, 44, 118)
}

/// The accent the interactive controls take: the theme accent painted legible, the value the
/// shared accent rules resolve a tinted switch or card ring to. The brand stays with the marks.
fn control_accent() -> PreviewColor {
    let PreviewColor(r, g, b) = system_accent();
    let [r, g, b] = tessera_ui::accent::painted_accent([r, g, b], false);
    PreviewColor(r, g, b)
}

/// Whether the pixel at `(x, y)` of a BGRA `width`-wide buffer is near `target`. The texture
/// stores colour premultiplied by alpha, so the pixel is un-multiplied before the compare.
fn pixel_near(
    bytes: &[u8],
    width: usize,
    x: usize,
    y: usize,
    target: PreviewColor,
    tol: u8,
) -> bool {
    let px = &bytes[(y * width + x) * 4..][..4];
    let a = u16::from(px[3]);
    if a < 32 {
        return false;
    }
    let un = |v: u8| ((u16::from(v) * 255 + a / 2) / a).min(255) as u8;
    un(px[2]).abs_diff(target.0) <= tol
        && un(px[1]).abs_diff(target.1) <= tol
        && un(px[0]).abs_diff(target.2) <= tol
}

/// The width of the inset ring band that hugs the left edge of a painted widget.
fn inset_band(bytes: &[u8], width: usize, height: usize, ring: PreviewColor) -> usize {
    let y = height / 2;
    (0..width)
        .take_while(|&x| pixel_near(bytes, width, x, y, ring, 8))
        .count()
}

/// The ring of a focused item follows the width of its look's table and nothing else in the
/// item's neighbourhood draws it — GTK flags every ancestor of the focused widget
/// `:focus-visible` too.
fn item_ring_fault(
    name: &str,
    win: &OpenPreferences,
    item: &gtk4::Widget,
    ring: PreviewColor,
    expected: usize,
) -> Option<String> {
    let (bytes, w, h) = paint("the focused item", &win.window, item);
    let band = inset_band(&bytes, w, h, ring);
    if band != expected {
        return Some(format!(
            "the {name} look rings its item {band} px wide, the table says {expected} px; expected ring {ring:?}; middle row {:?}",
            (0..w.min(12))
                .map(|x| pixel_rgb(&bytes, w, x, h / 2))
                .collect::<Vec<_>>()
        ));
    }

    // Only the item draws the ring: the ancestors GTK flags `:focus-visible` draw none.
    let container = item
        .ancestor(gtk4::ScrolledWindow::static_type())
        .and_then(|scrolled| scrolled.parent())
        .expect("the container around the item");
    let bounds = item
        .compute_bounds(&container)
        .expect("the item has bounds in its container");
    let (bytes, w, h) = paint("the item container", &win.window, &container);
    let (x0, y0) = (bounds.x() as usize, bounds.y() as usize);
    let (x1, y1) = (x0 + bounds.width() as usize, y0 + bounds.height() as usize);
    let strays: Vec<(usize, usize)> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let near_row = x + 4 >= x0 && x <= x1 + 4 && y + 4 >= y0 && y <= y1 + 4;
            !near_row && pixel_near(&bytes, w, x, y, ring, 16)
        })
        .collect();
    // An ancestor's ring is a band along an edge; the few ring-coloured pixels that remain are
    // the rounded corners of the window and text drawn in the accent ink (a line of 24 or more
    // in one row or column is a ring).
    let longest = |key: fn(&(usize, usize)) -> usize| {
        let mut counts = std::collections::HashMap::new();
        for p in &strays {
            *counts.entry(key(p)).or_insert(0_usize) += 1;
        }
        counts.values().copied().max().unwrap_or(0)
    };
    if longest(|p| p.0).max(longest(|p| p.1)) < 24 {
        return None;
    }
    Some(format!(
        "the {name} look rings only the item, found {} ring pixels off it (x {:?}..{:?}, y {:?}..{:?}; row box {x0},{y0}..{x1},{y1}, container {w}x{h})",
        strays.len(),
        strays.iter().map(|p| p.0).min(),
        strays.iter().map(|p| p.0).max(),
        strays.iter().map(|p| p.1).min(),
        strays.iter().map(|p| p.1).max(),
    ))
}

/// The ring fades in with the focus, so a paint right after the focus can be early: the checks
/// repeat for a short while and fail on what the last paint shows.
fn assert_item_ring(
    name: &str,
    win: &OpenPreferences,
    item: &gtk4::Widget,
    ring: PreviewColor,
    expected: usize,
) {
    let mut fault = None;
    for _ in 0..30 {
        fault = item_ring_fault(name, win, item, ring, expected);
        if fault.is_none() {
            return;
        }
        settle_frames(&win.window);
    }
    panic!("{}", fault.unwrap_or_default());
}

/// The focus ring of the item, per look: the width of its look's table (every look rings 2 px
/// in the neutral focus outline), and only the item draws it —
/// GTK flags every ancestor of the focused widget `:focus-visible` too. The list item of the
/// search results is the item the search results name.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_item_ring_width_follows_each_look_and_only_the_item_rings() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        install_theme_colors();
        force_scheme(false);
        for (name, look) in looks() {
            let win = open(&format!("ring.{name}"), look.clone());
            let win_dark = win.window.has_css_class("tessera-dark");
            // Every look rings its item in the neutral focus outline: the rule that wins
            // (`accent_sidebar_focus_rules`, above the window stylesheet) paints
            // `focus_ring::color`, whatever the look's accent.
            let (ring, expected) = (focus(win_dark), 2);
            let root = win.window.upcast_ref::<gtk4::Widget>();
            let list = sidebar(root);
            let rows = sidebar_rows(&list);
            assert!(rows.len() > 1, "the sidebar has rows to focus");
            let row = rows[1].clone();
            row.grab_focus();
            win.window.set_focus_visible(true);
            settle_frames(&win.window);
            assert!(row.has_visible_focus(), "the focused row shows its ring");
            assert_item_ring(name, &win, row.upcast_ref(), ring, expected);

            // The item of the search results: a button in the popover under the field.
            let win = open(&format!("searchRing.{name}"), look);
            let root = win.window.upcast_ref::<gtk4::Widget>();
            let search: gtk4::SearchEntry =
                find_typed(root).expect("the window has a search entry");
            let results = search_results_list(root).expect("the search fills its results list");
            search.set_text("layout");
            assert!(
                support::wait_until(|| {
                    descendants(results.upcast_ref())
                        .iter()
                        .any(|widget| widget.is::<gtk4::Button>())
                }),
                "the search results populate after debouncing"
            );
            let button = descendants(results.upcast_ref())
                .into_iter()
                .find_map(|widget| widget.downcast::<gtk4::Button>().ok())
                .expect("a result button");
            button.grab_focus();
            win.window.set_focus_visible(true);
            settle_frames(&win.window);
            assert!(
                button.has_visible_focus(),
                "the focused result shows its ring"
            );
            assert_item_ring(name, &win, button.upcast_ref(), ring, expected);
        }
    });
}

/// A changed system accent (not the teal of the brand) reaches the chips and the add-row buttons:
/// a chip takes the accent the theme names, an add-row button that accent kept legible on the
/// scheme in force, as computed colour.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_changed_system_accent_reaches_the_chips_and_the_add_row_buttons() {
    gtk4::test_synced(|| {
        let win = open("systemAccent.chips", Rc::new(SystemAccentLook));
        let root = win.window.upcast_ref::<gtk4::Widget>();
        let sidebar_box = find_widget(root, &|w: &gtk4::Widget| w.has_css_class("tessera-sidebar"))
            .expect("the sidebar")
            .downcast::<gtk4::Box>()
            .expect("a box");
        let chip = gtk4::Label::new(Some("chip"));
        chip.add_css_class("tessera-seal");
        let add = gtk4::Button::with_label("add");
        add.add_css_class("tessera-add-row");
        sidebar_box.append(&chip);
        sidebar_box.append(&add);
        settle_frames(&win.window);
        // The accent the theme in force names: the synthetic one of the stand-in theme where
        // there is none, Greybird's or Adwaita's own in a native session.
        #[allow(deprecated)]
        let accent = win
            .window
            .style_context()
            .lookup_color("accent_bg_color")
            .map_or_else(system_accent, |c| {
                let channel = |v: f32| (v * 255.0).round() as u8;
                PreviewColor(channel(c.red()), channel(c.green()), channel(c.blue()))
            });
        let dark = win.window.has_css_class(tessera_ui_tables::gtk::DARK_CLASS);
        let effective =
            tessera_ui::accent::raw_accent_in_force(dark).unwrap_or([accent.0, accent.1, accent.2]);
        let legible = label_paint(effective, dark).text();
        let near = |color: gtk4::gdk::RGBA, accent: PreviewColor, what: &str| {
            let channel = |c: f32| (c * 255.0).round() as i32;
            let got = (
                channel(color.red()),
                channel(color.green()),
                channel(color.blue()),
            );
            let want = (
                i32::from(accent.0),
                i32::from(accent.1),
                i32::from(accent.2),
            );
            assert!(
                (got.0 - want.0).abs() <= 2
                    && (got.1 - want.1).abs() <= 2
                    && (got.2 - want.2).abs() <= 2,
                "{what} reads {got:?}, the system accent is {want:?}"
            );
        };
        near(chip.color(), accent, "a chip");
        near(
            add.first_child().expect("the label of the button").color(),
            PreviewColor(legible[0], legible[1], legible[2]),
            "an add-row button",
        );
    });
}

fn label_paint(accent: [u8; 3], dark: bool) -> tessera_ui::accent::AccentPaint {
    use tessera_ui::toolkit::names::{Color, ColorScheme, ThemePalette};
    use tessera_ui_gtk_toolkit::preferences::GtkThemePalette;
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let ground = |role| {
        let color = GtkThemePalette.color(role, scheme);
        [color.red, color.green, color.blue]
    };
    tessera_ui::accent::AccentPaint::in_preferences(
        accent,
        dark,
        ground(Color::WindowBackground),
        ground(Color::Card),
        ground(Color::Sidebar),
    )
}

#[test]
#[ignore = "live session: reads the colours GTK draws"]
fn accent_labels_follow_a_free_colour_in_both_looks() {
    gtk4::test_synced(|| {
        use tessera_ui::system_appearance::{
            follow_system_appearance, stop_following_system_appearance,
        };
        use tessera_ui_test_support::adapters::FakeSystemAppearance;

        let _exclusive = support::exclusive();
        let display = gtk4::gdk::Display::default().expect("a display");
        let theme = gtk4::CssProvider::new();
        theme.load_from_string("@define-color card_bg_color #e4e9ee; @define-color sidebar_bg_color #dae0e6; @define-color window_bg_color #f4f5f6;");
        gtk4::style_context_add_provider_for_display(
            &display,
            &theme,
            gtk4::STYLE_PROVIDER_PRIORITY_SETTINGS,
        );
        let previous = tessera_ui::accent::user_accent();
        let blue = [53, 132, 228];
        let system = FakeSystemAppearance::watching(Some(blue));
        follow_system_appearance(system);
        let xfce: Rc<dyn GtkLook> = Rc::new(PlainLook::xfce());
        for (name, look) in looks().into_iter().chain([("xfce-custom", xfce)]) {
            let win = open(&format!("labels.{name}"), look);
            let root = win.window.upcast_ref::<gtk4::Widget>();
            let host = find_widget(root, &|w| w.has_css_class("tessera-sidebar"))
                .unwrap()
                .downcast::<gtk4::Box>()
                .unwrap();
            let action = gtk4::Button::with_label("Apply");
            action.add_css_class("suggested-action");
            let tag = gtk4::Label::new(Some("Tag"));
            tag.add_css_class("tessera-tag-brand");
            let link = gtk4::Button::with_label("Link");
            link.add_css_class("link");
            let add = gtk4::Button::with_label("Add layout");
            add.add_css_class("tessera-add-row");
            host.append(&action);
            host.append(&tag);
            host.append(&link);
            host.append(&add);
            for (free, pick) in [
                (None, blue),
                (Some([205, 77, 32]), [205, 77, 32]),
                (Some([175, 255, 0]), [175, 255, 0]),
                (Some(blue), blue),
            ] {
                tessera_ui::plugin::notify_accent(free);
                settle_frames(&win.window);
                let dark = win.window.has_css_class(tessera_ui_tables::gtk::DARK_CLASS);
                let roles = label_paint(pick, dark);
                let ([r, g, b], ink) = roles.action(true);
                let (pixels, _, _) = paint("action", &win.window, &action);
                assert!(
                    any_pixel_near(&pixels, PreviewColor(r, g, b), 2),
                    "{name} {free:?}: primary face did not repaint"
                );
                assert!(
                    any_pixel_near(&pixels, PreviewColor(ink[0], ink[1], ink[2]), 2),
                    "{name} {free:?}: primary caption did not repaint"
                );
                for (color, expected) in [
                    (action.first_child().unwrap().color(), ink),
                    (tag.color(), roles.tag().1),
                    (link.first_child().unwrap().color(), roles.text()),
                    (add.first_child().unwrap().color(), roles.text()),
                ] {
                    let actual = [color.red(), color.green(), color.blue()]
                        .map(|c| (c * 255.).round() as u8);
                    assert_eq!(actual, expected, "{name} {free:?}");
                }
                let (window_pixels, width, _) = paint("preferences", &win.window, root);
                for (what, widget, ink) in [
                    ("tag", tag.upcast_ref::<gtk4::Widget>(), roles.tag().1),
                    ("link", link.upcast_ref::<gtk4::Widget>(), roles.text()),
                    ("add link", add.upcast_ref::<gtk4::Widget>(), roles.text()),
                ] {
                    let bounds = widget.compute_bounds(root).expect("the widget is laid out");
                    let (x, y) = (
                        bounds.x().floor() as usize + 5,
                        (bounds.y() + bounds.height() / 2.0).floor() as usize,
                    );
                    let ground = pixel_rgb(&window_pixels, width, x, y);
                    let ratio =
                        tessera_ui::wcag::contrast_ratio(ink.map(f64::from), ground.map(f64::from));
                    assert!(
                        ratio >= 4.5,
                        "{name} {free:?}: {what} {ink:?} on {ground:?} is {ratio:.2}:1"
                    );
                }
            }
        }
        stop_following_system_appearance();
        tessera_ui::plugin::notify_accent(previous);
        gtk4::style_context_remove_provider_for_display(&display, &theme);
    });
}
