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
        let window = support::open_preferences(&app, look).open();
        window.set_default_size(1120, 800);
        assert!(wait_until(|| window.is_mapped() && window.width() > 0));

        let tag = shown(&window, SectionId::About, "tessera-pill-muted").remove(0);
        let share = || tag.color().alpha() / window.color().alpha();
        assert!((share() - 0.8).abs() < 0.01, "light: {}", share());
        let key = shown(&window, SectionId::About, "tessera-kbd").remove(0);
        assert!(
            alpha_at(&key, 2, key.height() as usize / 2) > 0,
            "the key is filled"
        );
        apply_and_check(&adw, "Greybird-dark", ColorScheme::Dark);
        settle();
        assert!((share() - 0.66).abs() < 0.01, "dark: {}", share());
        apply_and_check(&adw, "Greybird", ColorScheme::Light);

        let chip = shown(&window, SectionId::Layouts, CHIP_CLASS)
            .into_iter()
            .find(|chip| {
                chip.downcast_ref::<gtk4::Button>()
                    .and_then(ButtonExt::label)
                    .is_some_and(|label| label.ends_with('%'))
            })
            .expect("the page shows its ratio chips");
        // 6 px in, the top edge is drawn at the 8 px radius of a control and not at a round end.
        chip.set_state_flags(gtk4::StateFlags::CHECKED, false);
        settle();
        assert_eq!(alpha_at(&chip, 6, 0), 0, "a chip is a pill");
        let row = chip.parent().expect("the chips stand in a row");
        for class in [
            "tessera-mon-nodes",
            AREA_SEGMENT_STYLE.trim_start_matches('.'),
        ] {
            row.add_css_class(class);
            settle();
            assert!(alpha_at(&chip, 6, 0) > 0, "{class}: the chip is a pill");
            row.remove_css_class(class);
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
