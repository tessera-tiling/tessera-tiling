// SPDX-License-Identifier: GPL-3.0-or-later
//! The chips, the search key and the tags of the libadwaita window, read from what they paint: a
//! rule that loses the cascade fails here.

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::names::AREA_SEGMENT_STYLE;
use tessera_ui_adwaita::platform::color_scheme::ColorScheme;
use tessera_ui_linux_test_support::gtk::{descendants, section_stack};
use tessera_ui_tables::gtk::CHIP_CLASS;

use crate::support;
use crate::support::session::{apply_and_check, style_session};
use crate::support::{settle_for, wait_until};

fn settle() {
    settle_for(20, std::time::Duration::from_millis(10));
}

/// The mapped widgets with `class`, on the page `section` of a wide window.
fn shown(window: &gtk4::ApplicationWindow, section: SectionId, class: &str) -> Vec<gtk4::Widget> {
    let root = window.upcast_ref::<gtk4::Widget>();
    section_stack(root).set_visible_child_name(section.id());
    settle();
    descendants(root)
        .into_iter()
        .filter(|widget| widget.has_css_class(class) && widget.is_mapped())
        .collect()
}

/// The opacity `widget` paints at (`x`, `y`) of its border box.
fn alpha_at(widget: &gtk4::Widget, x: usize, y: usize) -> u8 {
    let width = widget
        .compute_bounds(widget)
        .expect("the widget is laid out")
        .width() as usize;
    support::painted_pixels(widget)[(y * width + x) * 4 + 3]
}

/// The tag of a custom layout that fails, as the window draws it in both schemes: the ink reads
/// on the tint over whatever lies under it, after each switch of the same window.
#[test]
#[ignore = "needs x11-bare: the tag is painted on a GTK display"]
fn the_failure_tag_reads_on_what_lies_under_it_in_both_schemes() {
    const TEST: &str = "the_failure_tag_reads_on_what_lies_under_it_in_both_schemes";
    if !support::test_env::require_profile(TEST, &["x11-bare", "x11", "all"])
        || !support::libadwaita_or_unrun(TEST)
    {
        return;
    }
    support::synced(|| {
        let (adw, look, app) = style_session("AdwControls", "Failure");
        let mut model = tessera_ui::PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &tessera_i18n::Localizer::with_locale("en"),
        );
        model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        model.layouts.custom_layouts = vec![tessera_ui::preferences::CustomLayoutRow {
            id: "broken".to_owned(),
            name: "broken.js".to_owned(),
            status: tessera_ui::preferences::CustomLayoutStatus::Fails("line 1".to_owned()),
        }];
        apply_and_check(&adw, "Greybird", ColorScheme::Light);
        let window = support::open_preferences(&app, look).model(model).open();
        window.set_default_size(1120, 800);
        assert!(wait_until(|| window.is_mapped() && window.width() > 0));

        for (theme, scheme) in [
            ("Greybird", ColorScheme::Light),
            ("Greybird-dark", ColorScheme::Dark),
            ("Greybird", ColorScheme::Light),
        ] {
            apply_and_check(&adw, theme, scheme);
            settle();
            let find = || shown(&window, SectionId::Layouts, "tessera-pill-failure");
            assert!(wait_until(|| !find().is_empty()), "{theme}: no failure tag");
            let tag = find().remove(0);
            // The page is painted whole: the row may be scrolled out of the window.
            let page = section_stack(window.upcast_ref())
                .visible_child()
                .expect("the Layouts page");
            let label = tag
                .downcast_ref::<gtk4::Label>()
                .expect("the tag is a label");
            assert_eq!(label.text(), "Error");
            assert_eq!(tag.accessible_role(), gtk4::AccessibleRole::Label);
            let ink = tag.color();
            assert!(ink.alpha() == 1.0, "{theme}: {ink}");
            let ink = [ink.red(), ink.green(), ink.blue()].map(|v| (255.0 * v).round() as u8);
            let bounds = tag.compute_bounds(&page).expect("the tag is laid out");
            let pixels = support::painted_pixels(&page);
            let width = page.compute_bounds(&page).expect("page bounds").width() as usize;
            let y = (bounds.y() + bounds.height() / 2.0) as usize;
            let rgb = |x: usize| {
                let at = (y * width + x) * 4;
                [pixels[at + 2], pixels[at + 1], pixels[at]]
            };
            let fill = rgb(bounds.x() as usize + 3);
            assert_ne!(
                fill,
                rgb(bounds.x() as usize - 3),
                "{theme}: the tint is not drawn"
            );
            let ratio = tessera_ui::wcag::contrast_ratio(ink.map(f64::from), fill.map(f64::from));
            assert!(ratio >= 4.5, "{theme}: {ink:?} on {fill:?} is {ratio:.2}:1");
        }
    });
}

#[test]
#[ignore = "needs x11-bare: the controls are painted on a GTK display"]
fn the_chips_the_search_key_and_a_muted_tag_paint_the_declared_look() {
    const TEST: &str = "the_chips_the_search_key_and_a_muted_tag_paint_the_declared_look";
    if !support::test_env::require_profile(TEST, &["x11-bare", "x11", "all"])
        || !support::libadwaita_or_unrun(TEST)
    {
        return;
    }
    support::synced(|| {
        let (adw, look, app) = style_session("AdwControls", "Painted");
        apply_and_check(&adw, "Greybird", ColorScheme::Light);
        let mut model = tessera_ui::PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &tessera_i18n::Localizer::with_locale("en"),
        );
        model.monitor_move_targets = vec![(1, "Display 1".into()), (2, "Display 2".into())];
        let window = support::open_preferences(&app, look).model(model).open();
        window.set_default_size(1120, 800);
        assert!(wait_until(|| window.is_mapped() && window.width() > 0));

        let tag = shown(&window, SectionId::About, "tessera-pill-muted").remove(0);
        let share = || tag.color().alpha() / window.color().alpha();
        assert!((share() - 0.8).abs() < 0.01, "light: {}", share());
        let key = shown(&window, SectionId::About, "tessera-kbd")
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("no search key in a window {} px wide", window.width()));
        assert!(
            alpha_at(&key, 2, key.height() as usize / 2) > 0,
            "the key is filled"
        );
        apply_and_check(&adw, "Greybird-dark", ColorScheme::Dark);
        settle();
        assert!((share() - 0.66).abs() < 0.01, "dark: {}", share());
        apply_and_check(&adw, "Greybird", ColorScheme::Light);

        let radius = tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Gnome)
            .control_radius as usize;
        let segment = shown(
            &window,
            SectionId::Shortcuts,
            AREA_SEGMENT_STYLE.trim_start_matches('.'),
        )
        .into_iter()
        .next()
        .expect("the shortcut filter is shown");
        assert!(
            descendants(&segment)
                .iter()
                .filter(|widget| widget.has_css_class(CHIP_CLASS))
                .count()
                >= 2
        );
        let x = radius + 2;
        let width = segment
            .compute_bounds(&segment)
            .expect("filter bounds")
            .width() as usize;
        assert!(
            alpha_at(&segment, x, 0) > alpha_at(&segment, 0, 0)
                && alpha_at(&segment, width - 1 - x, 0) > alpha_at(&segment, width - 1, 0),
            "the filter ends are rounded too far"
        );

        // A tag is a pill: on its top row both ends start where the arc of its core radius does.
        let drawn = tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Gnome);
        let pill = shown(&window, SectionId::About, "tessera-pill-muted").remove(0);
        let bounds = pill.compute_bounds(&pill).expect("tag bounds");
        let (pill_width, pill_height) = (bounds.width() as usize, bounds.height() as usize);
        let pixels = support::painted_pixels(&pill);
        let reach = (drawn.areas.tag.radius as usize).min(pill_height / 2);
        // Where a corner of that radius crosses the middle of the top row of pixels.
        let arc = (reach as f64 - (reach as f64 - 0.25).sqrt()) as usize;
        let half = pixels[pill_width / 2 * 4 + 3] / 2;
        let covered = |x: &usize| pixels[x * 4 + 3] > half;
        let start = (0..pill_width).find(covered).expect("the tag is drawn");
        let end = pill_width - 1 - (0..pill_width).rfind(covered).expect("the tag is drawn");
        assert!(
            start >= arc && end >= arc,
            "a tag is not a pill: radius {reach}, ends at {start} and {end} px, arc at {arc}"
        );

        let map = shown(&window, SectionId::Session, "tessera-mon-nodes")
            .into_iter()
            .next()
            .expect("the monitor map is shown");
        let monitors: Vec<_> = descendants(&map)
            .into_iter()
            .filter(|widget| widget.has_css_class(CHIP_CLASS) && widget.is_mapped())
            .collect();
        assert!(!monitors.is_empty(), "the monitor map shows chips");
        for monitor in &monitors {
            let width = monitor
                .compute_bounds(monitor)
                .expect("monitor bounds")
                .width() as usize;
            assert!(
                alpha_at(monitor, x, 0) > alpha_at(monitor, 0, 0)
                    && alpha_at(monitor, width - 1 - x, 0) > alpha_at(monitor, width - 1, 0),
                "a monitor is rounded too far"
            );
        }
        window.close();
    });
}

#[test]
#[ignore = "needs a display for the rendered failure glyph"]
fn failure_icon_contrast_in_both_schemes() {
    use tessera_ui_linux_test_support::gtk::error_banner::{
        assert_icon_contrast, window_with_failed_save,
    };

    const TEST: &str = "failure_icon_contrast_in_both_schemes";
    if !crate::support::test_env::require_profile(
        TEST,
        &["x11-bare", "x11", "all", "gnome-wayland"],
    ) || !crate::support::libadwaita_or_unrun(TEST)
    {
        return;
    }
    crate::support::synced(|| {
        let (adw, look, app) = style_session("AdwContrast", "Failure");
        let window = window_with_failed_save(&app, look, 1280);
        let manager = adw.style_manager().expect("style manager");
        let original = manager.property_value("color-scheme");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for (theme, scheme) in [
                ("Greybird", ColorScheme::Light),
                ("Greybird-dark", ColorScheme::Dark),
            ] {
                apply_and_check(&adw, theme, scheme);
                assert_icon_contrast(&window);
            }
            let _contrast = std::mem::DropGuard::new((), |()| {
                tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(false);
            });
            for (theme, scheme) in [
                ("Greybird", ColorScheme::Light),
                ("Greybird-dark", ColorScheme::Dark),
            ] {
                apply_and_check(&adw, theme, scheme);
                tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(true);
                assert_icon_contrast(&window);
            }
        }));
        manager.set_property_from_value("color-scheme", &original);
        if let Err(payload) = result {
            std::panic::resume_unwind(payload);
        }
        window.destroy();
    });
}

#[test]
#[ignore = "needs a libadwaita display and AT-SPI"]
fn native_failure_announcements() {
    crate::support::synced(|| {
        let (_adw, look, app) = style_session("AdwAnnouncement", "Failure");
        tessera_ui_linux_test_support::gtk::error_banner::native_failure_announcements(&app, look);
    });
}

/// The number field, the stepper and the tray of a filter take the tint that the core gives the
/// scheme, and an option of the Rules page is as high as the least target.
#[test]
#[ignore = "needs x11-bare: the controls are painted on a GTK display"]
fn the_fields_paint_the_tint_of_their_scheme_and_an_option_is_one_target_high() {
    use tessera_ui::toolkit::design_values::DesignValues;
    use tessera_ui::toolkit::layout::TranslationTable;

    const TEST: &str = "the_fields_paint_the_tint_of_their_scheme_and_an_option_is_one_target_high";
    if !support::test_env::require_profile(TEST, &["x11-bare", "x11", "all", "gnome-wayland"])
        || !support::libadwaita_or_unrun(TEST)
    {
        return;
    }
    support::synced(|| {
        let (adw, look, app) = style_session("AdwControls", "Fields");
        let mut model = tessera_ui::PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &tessera_i18n::Localizer::with_locale("en"),
        );
        // A disabled number field is painted fainter.
        model.floating.float_small_windows = true;
        apply_and_check(&adw, "Greybird", ColorScheme::Light);
        let window = support::open_preferences(&app, look).model(model).open();
        window.set_default_size(1120, 800);
        assert!(wait_until(|| window.is_mapped() && window.width() > 0));
        let tray = AREA_SEGMENT_STYLE.trim_start_matches('.');
        for (theme, scheme, dark) in [
            ("Greybird", ColorScheme::Light, false),
            ("Greybird-dark", ColorScheme::Dark, true),
        ] {
            apply_and_check(&adw, theme, scheme);
            for (section, name, from_end) in [
                (SectionId::Rules, "spinbutton", None),
                (SectionId::Layouts, "tessera-stepper", None),
                // The chosen part of a filter covers the tray, and it is not the last one here.
                (SectionId::Shortcuts, tray, Some(2)),
            ] {
                section_stack(window.upcast_ref()).set_visible_child_name(section.id());
                settle();
                let widget = descendants(window.upcast_ref())
                    .into_iter()
                    .find(|widget| {
                        widget.is_mapped()
                            && (widget.css_name() == name || widget.has_css_class(name))
                    })
                    .unwrap_or_else(|| panic!("{theme}: no {name}"));
                let bounds = widget.compute_bounds(&widget).expect("bounds of the field");
                let x = from_end.map_or(4, |end| bounds.width() as usize - end);
                let painted = alpha_at(&widget, x, bounds.height() as usize / 2);
                let share = f64::from(painted) / 255.0 / f64::from(widget.color().alpha());
                let tint = DesignValues::adwaita_field_tint(dark);
                assert!(
                    (share - tint).abs() < 0.005,
                    "{theme}: the ground of the {name} is {share:.3} of the text, not {tint}"
                );
            }
        }

        let options = shown(&window, SectionId::Rules, "tessera-option");
        assert_eq!(options.len(), 2, "the defaults for the unmatched windows");
        let least = tessera_ui_tables::adwaita::Libadwaita
            .metric(tessera_ui::toolkit::names::Measure::MinTarget);
        for option in options {
            let radio = option.first_child().expect("the radio of the option");
            let bounds = radio.compute_bounds(&option).expect("bounds of the radio");
            assert_eq!(bounds.height() as u32, least, "the height of an option");
        }
        window.close();
    });
}

/// The dark card of the first window is painted once, and its key caps stand on it with the face
/// that the core declares.
#[test]
#[ignore = "needs x11-bare: the window is painted on a GTK display"]
fn the_first_window_paints_one_dark_card_under_its_key_caps() {
    const TEST: &str = "the_first_window_paints_one_dark_card_under_its_key_caps";
    if !support::test_env::require_profile(TEST, &["x11-bare", "x11", "all"])
        || !support::libadwaita_or_unrun(TEST)
    {
        return;
    }
    support::synced(|| {
        let (adw, look, app) = style_session("AdwControls", "FirstWindow");
        apply_and_check(&adw, "Greybird-dark", ColorScheme::Dark);
        let mut model = tessera_ui::PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &tessera_i18n::Localizer::with_locale("en"),
        );
        model.drawn =
            tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Gnome);
        model.welcome = Some(tessera_ui::preferences::Welcome {
            can_arrange: true,
            start_at_login: Some(true),
            needs_permission: false,
        });
        let face = model.drawn.keycap.dark_face.expect("GNOME declares a face");
        let session = model.clone();
        tessera_ui_gtk_toolkit::configure_application_with_look(
            &app,
            look,
            model,
            tessera_ui_gtk_toolkit::preferences::PreferencesServices::new(
                std::rc::Rc::new(move || session.clone()),
                std::rc::Rc::new(|_| Ok(())),
            ),
        );
        app.activate_action(tessera_ui::PREFERENCES_ACTION, None);
        assert!(wait_until(|| app
            .windows()
            .first()
            .is_some_and(|window| window.is_mapped() && window.width() > 0)));
        let window = app.windows().remove(0);
        settle();
        let root = window.child().expect("the content");
        let key = descendants(&root)
            .into_iter()
            .find(|widget| widget.has_css_class("keycap") && widget.is_mapped())
            .expect("a key cap");
        let window_widget = window.upcast_ref::<gtk4::Widget>();
        let width = window_widget
            .compute_bounds(window_widget)
            .expect("the window is laid out")
            .width() as usize;
        let pixels = support::painted_pixels(window_widget);
        let cap = key
            .compute_bounds(window_widget)
            .expect("key cap in the window");
        let middle = (cap.y() + cap.height() / 2.0) as usize;
        // The bytes are blue, green, red, alpha.
        let at = |x: f32| {
            let start = (middle * width + x as usize) * 4;
            [pixels[start + 2], pixels[start + 1], pixels[start]]
        };
        let near = |seen: [u8; 3], wanted: [u8; 3]| {
            seen.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 1)
        };
        // `--card` of the dark GNOME prototype.
        let card = [0x34, 0x34, 0x37];
        let ground = at(cap.x() - 3.0);
        assert!(near(ground, card), "the card is {ground:?}, not {card:?}");
        let share = f64::from(face.alpha) / 100.0;
        let wanted = card
            .map(|part: u8| (f64::from(part) + (255.0 - f64::from(part)) * share).round() as u8);
        let seen = at(cap.x() + 3.0);
        assert!(
            near(seen, wanted),
            "the key cap is {seen:?}, not {wanted:?}"
        );
        window.destroy();
    });
}
