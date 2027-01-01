// SPDX-License-Identifier: GPL-3.0-or-later
//! The logical value of every drawn token lives once, in `DrawnValues`. The diagram and
//! preview geometry stay literals; the preview and picture colours derive from theme roles,
//! the HUD reads its constants, and the brand tokens stay for the icon only.

use tessera_core::geometry::Rect;
use tessera_ui::Design;
use tessera_ui::brand::{DARK, LIGHT};
use tessera_ui::hud::HUD_CARD;
use tessera_ui::preferences::diagram::LineEnds;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::{Color, ColorSpec};
use tessera_ui::wcag::contrast_ratio;

const TEXT_CONTRAST: f64 = 4.5;

#[test]
fn a_drag_grip_keeps_its_dot_grid_and_minimum_radius() {
    use tessera_ui::toolkit::design_values::DesignValues;

    let (dots, radius) = DesignValues::drag_grip(10.0, 20.0);
    assert_eq!(
        dots,
        [
            (3.0, 4.0),
            (3.0, 10.0),
            (3.0, 16.0),
            (7.0, 4.0),
            (7.0, 10.0),
            (7.0, 16.0)
        ]
    );
    assert_eq!(radius, 1.25);
    let (dots, radius) = DesignValues::drag_grip(5.0, 10.0);
    assert_eq!(dots[5], (3.5, 8.0));
    assert_eq!(radius, 1.0);
}

#[test]
fn monitor_fill_uses_selection_and_replaces_the_blend_in_high_contrast() {
    for (selected, contrast, expected) in [
        (true, None, [14, 28, 35]),
        (false, None, [44, 22, 11]),
        (true, Some([9, 8, 7]), [9, 8, 7]),
        (false, Some([9, 8, 7]), [9, 8, 7]),
    ] {
        assert_eq!(
            DrawnValues::windows_monitor_fill(
                selected,
                [0; 3],
                [100, 200, 250],
                [200, 100, 50],
                contrast,
            ),
            expected,
        );
    }
}

#[test]
fn windows_accent_fallback_reads_base_before_shades_even_when_shades_succeed() {
    use std::cell::RefCell;

    let base = [3, 4, 5];
    let light = [20, 30, 40];
    let dark = [50, 60, 70];
    for (is_dark, shades, expected) in [
        (false, Some([light, dark]), light),
        (true, Some([light, dark]), dark),
        (true, None, base),
    ] {
        let reads = RefCell::new(Vec::new());
        let accent = DrawnValues::fluent_control_accent(
            is_dark,
            None,
            || {
                reads.borrow_mut().push("shades");
                shades
            },
            || {
                reads.borrow_mut().push("base");
                base
            },
        );
        assert_eq!(accent, expected);
        assert_eq!(reads.into_inner(), ["base", "shades"]);
    }
}

/// WinUI draws its windows on a thread that nobody tells the accent, so that thread reads what the
/// thread that knows it published.
#[test]
fn a_thread_that_was_told_nothing_paints_the_published_accent() {
    use tessera_ui::accent::{
        publish_accent_in_force, raw_accent_in_force, report_system_accent, user_accent,
    };
    use tessera_ui::plugin::notify_accent;

    let on_the_window = || {
        std::thread::spawn(|| (user_accent(), raw_accent_in_force(false)))
            .join()
            .unwrap()
    };
    let (system, chosen) = ([0xff, 0x95, 0x00], [0x33, 0x66, 0x99]);
    report_system_accent(system);
    assert_eq!(on_the_window(), (None, None), "nothing is published yet");
    for accent in [None, Some(chosen), None] {
        notify_accent(accent);
        publish_accent_in_force();
        assert_eq!(on_the_window(), (accent, Some(accent.unwrap_or(system))));
    }
    let told = std::thread::spawn(|| {
        notify_accent(None);
        raw_accent_in_force(false)
    });
    assert_eq!(told.join().unwrap(), None, "a told thread reads its own");
}

#[test]
fn a_windows_text_in_the_accent_follows_a_chosen_colour_and_else_the_shade_of_fluent() {
    use tessera_ui::accent::AccentPaint;
    use tessera_ui::plugin::notify_accent;

    let chosen = [0xc2, 0x41, 0x0f];
    for (dark, card, step) in [(false, [0xfb; 3], -2), (true, [0x2b; 3], 3)] {
        let paint = AccentPaint::new(chosen, dark, card);
        let shade = |asked: i8| (asked == step).then_some([1, 2, 3]);
        notify_accent(None);
        assert_eq!(
            DrawnValues::windows_accent_text(dark, paint, shade),
            [1, 2, 3]
        );
        assert_eq!(
            DrawnValues::windows_accent_text(dark, paint, |_| None),
            paint.text(),
            "Windows gives no shade"
        );
        assert!(!DrawnValues::windows_link_takes_accent_text(true, false));

        notify_accent(Some(chosen));
        assert_eq!(
            DrawnValues::windows_accent_text(dark, paint, shade),
            paint.text()
        );
        for (enabled, contrast) in [(true, false), (true, true), (false, false), (false, true)] {
            assert_eq!(
                DrawnValues::windows_link_takes_accent_text(enabled, contrast),
                enabled && !contrast,
                "enabled={enabled} contrast={contrast}"
            );
        }
    }
    notify_accent(None);
}

#[test]
fn a_bare_page_end_keeps_the_tail_without_a_second_group_gap() {
    assert_eq!(DrawnValues::page_bottom_margin(22, false), 112);
    assert_eq!(DrawnValues::page_bottom_margin(22, true), 90);
    assert_eq!(DrawnValues::page_bottom_margin(16, false), 106);
}

#[test]
fn gtk_pill_paint_uses_monospace_and_keeps_muted_ink_legible() {
    use tessera_ui::toolkit::component::{Look, TagTone};
    use tessera_ui::toolkit::drawn::GtkPillColor;
    let drawn = DrawnValues::DEFAULT;
    for look in [Look::Code, Look::Command] {
        let pill = drawn.gtk_pill_paint(look, false).unwrap();
        assert!(pill.monospace);
        assert_eq!(pill.outline, GtkPillColor::Native(Color::Separator));
        assert_eq!(pill.ink, GtkPillColor::Native(Color::Text));
        assert_eq!(pill.fill, GtkPillColor::Spec(drawn.light.field));
    }
    let muted = |dark| {
        drawn
            .gtk_pill_paint(Look::Tag(TagTone::Muted), dark)
            .unwrap()
    };
    assert_eq!(muted(false).ink, GtkPillColor::StrongMutedLight);
    assert_eq!(muted(true).ink, GtkPillColor::Native(Color::SecondaryText));
}

#[test]
fn winui_filled_tags_drop_the_outline_except_in_high_contrast() {
    use tessera_ui::toolkit::component::{Look, TagTone};
    use tessera_ui::toolkit::drawn::WinTagSkin;
    let drawn = DrawnValues::for_design(Design::Windows);
    let effect = drawn.windows_tag_paint(Look::Effect, false);
    assert_eq!(effect.skin, WinTagSkin::AccentTint);
    assert_eq!(effect.border_width, 0);
    let contrast = drawn.windows_tag_paint(Look::Effect, true);
    assert_eq!(contrast.skin, WinTagSkin::ContrastWindow);
    assert_eq!(contrast.border_width, 1);
    let muted = drawn.windows_tag_paint(Look::Tag(TagTone::Muted), false);
    assert_eq!(
        muted.skin,
        WinTagSkin::Roles(Color::Separator, Color::SecondaryText)
    );
}

fn channels(color: PreviewColor) -> [f64; 3] {
    [color.0, color.1, color.2].map(f64::from)
}

fn assert_readable(text: PreviewColor, background: PreviewColor, what: &str) {
    let ratio = contrast_ratio(channels(text), channels(background));
    assert!(ratio >= TEXT_CONTRAST, "{what}: {ratio:.2}");
}

#[test]
fn the_default_holds_the_drawn_literals() {
    let values = DrawnValues::DEFAULT;
    assert_eq!(values.card.padding_inline, 16);
    assert_eq!(values.hud, HUD_CARD);
    assert_eq!(values.diagram.width, 72);
    assert_eq!(values.diagram.height, 48);
    assert_eq!(values.diagram.frame_radius, 3.0);
    assert_eq!(values.diagram.stroke, 1.6);
    assert_eq!(values.diagram.dash, 3.0);
    // `.diagram svg`: `stroke-linecap: round; stroke-linejoin: round`.
    assert_eq!(values.diagram.line_ends, LineEnds::Round);
    let area = Rect::new(0, 0, 160, 100).expect("a non-empty area");
    assert_eq!(values.preview.area, area);
    assert_eq!(values.preview.canvas_padding, 3.5);
    assert_eq!(values.preview.canvas_radius, 5.0);
    assert_eq!(values.preview.window_gap, 2.0);
    assert_eq!(values.preview.window_radius, 2.5);
    assert_eq!(values.preview.window_stroke, 0.75);
    assert_eq!(values.tray_thumbnail, area);
}

#[test]
fn the_preview_palettes_keep_the_colours_the_roles_resolve() {
    let values = DrawnValues::DEFAULT;
    for (scheme, dark) in [(values.dark, true), (values.light, false)] {
        let role = |color: Color| {
            let [red, green, blue] = color.srgb(dark);
            PreviewColor(red, green, blue)
        };
        let palette = scheme.preview;
        assert_eq!(palette.canvas, role(Color::WindowBackground));
        assert_eq!(palette.canvas_stroke, role(Color::Separator));
        assert_eq!(palette.accent.fill, role(Color::Accent));
        assert_eq!(palette.accent.stroke, role(Color::Accent));
        assert_eq!(palette.accent.dots, role(Color::OnAccent));
        assert_eq!(palette.window.stroke, role(Color::Accent));
        assert_eq!(palette.window.dots, role(Color::Accent));
    }
}

#[test]
fn drawn_blocks_hold_roles_not_hex() {
    let values = DrawnValues::DEFAULT;
    for (scheme, dark) in [(values.dark, true), (values.light, false)] {
        let role = |color: Color| {
            let [red, green, blue] = color.srgb(dark);
            PreviewColor(red, green, blue)
        };
        // The dark and light palettes, the rule fills and the toast pills name roles.
        assert_eq!(scheme.preview.accent.fill, role(Color::Accent));
        assert_eq!(scheme.preview.canvas, role(Color::WindowBackground));
        assert_eq!(scheme.toast.background, ColorSpec::role(Color::ToastFill));
        assert_eq!(
            scheme.toast.error_background,
            ColorSpec::role(Color::ToastErrorFill)
        );
        assert_eq!(scheme.field, ColorSpec::role(Color::Field));
        assert_eq!(scheme.inset_fill, ColorSpec::role(Color::Inset));
        assert_eq!(scheme.page, Some(ColorSpec::role(Color::WindowBackground)));
        // The picture backdrop and outline follow roles too.
        assert_eq!(scheme.picture.outline, role(Color::Separator));
        assert_eq!(scheme.picture.bar, role(Color::SecondaryText));
    }
}

#[test]
fn field_and_inset_are_roles_with_the_prototype_mix() {
    let values = DrawnValues::DEFAULT;
    for scheme in [values.dark, values.light] {
        // The field the reader types in and the inset well name their roles; the prototype
        // blend lives in the role the provider resolves, not in a literal here.
        assert_eq!(scheme.field, ColorSpec::role(Color::Field));
        assert_eq!(scheme.inset_fill, ColorSpec::role(Color::Inset));
    }
}

#[test]
fn the_brand_pairs_are_readable_in_both_schemes() {
    for (tokens, name) in [(DARK, "dark"), (LIGHT, "light")] {
        assert_readable(tokens.ink, tokens.brand, &format!("{name} brand ink"));
        assert_readable(tokens.brand, tokens.soft, &format!("{name} brand on soft"));
    }
}

#[test]
fn the_toast_is_the_overlay_in_both_schemes() {
    let values = DrawnValues::DEFAULT;
    for scheme in [values.dark, values.light] {
        let overlay = ColorSpec::role(Color::ToastFill);
        assert_eq!(scheme.toast.background, overlay);
        assert_eq!(
            scheme.toast.error_background,
            ColorSpec::role(Color::ToastErrorFill)
        );
        assert_eq!(scheme.toast.text, ColorSpec::role(Color::OnOverlay));
        // The fill follows the level the node carries; the rule lives in the core.
        assert_eq!(scheme.toast_fill(Level::Info), scheme.toast.background);
        assert_eq!(
            scheme.toast_fill(Level::Failure),
            scheme.toast.error_background
        );
    }
}

#[test]
fn the_card_and_the_toast_keep_their_corners_round() {
    let values = DrawnValues::DEFAULT;
    assert!(values.toast.pill_radius > values.card.radius);
    assert!(values.card.radius > values.control_radius);
    assert!(values.card.border_width > 0);
}

/// `.chip-btn` rounds at 99 px on every platform; the design's `--r-ctl` is the control radius.
#[test]
fn a_chip_is_a_pill_in_every_design() {
    for &design in Design::ALL {
        let values = DrawnValues::for_design(design);
        assert_eq!(values.chip.radius, values.pill.radius, "{design:?}");
        assert!(values.control_radius < values.chip.radius, "{design:?}");
    }
}

/// The constants a preview painter used to keep for itself: the windows of the spacing picture,
/// the stroke of the ring of the screen frame and the colour of a floating window's shadow.
#[test]
fn the_preview_painter_constants_are_declared_once() {
    let values = DrawnValues::DEFAULT;
    assert_eq!(values.preview.spacing_windows, 3);
    assert_eq!(
        tessera_ui::preview::spacing_rects(None, tessera_ui::preferences::Margins::default()).len()
            as u64,
        values.preview.spacing_windows,
        "the picture of the spacing arranges the declared count"
    );
    assert_eq!(values.screen.ring_stroke, 1.0);
    assert_eq!(values.thumbnail.shadow_color, PreviewColor(0, 0, 0));
}

#[test]
fn the_menu_thumbnail_is_a_smaller_translucent_copy_of_the_picture() {
    let values = DrawnValues::DEFAULT;
    let menu = values.menu;
    assert!(menu.backdrop_alpha > 0.0 && menu.backdrop_alpha < 1.0);
    assert!(menu.tile_radius < values.picture.small.radius);
    assert!(menu.badge_text_size < values.picture.badge.text);
}

#[test]
fn the_page_and_the_card_are_roles_in_both_schemes() {
    let values = DrawnValues::DEFAULT;
    for scheme in [values.dark, values.light] {
        assert_eq!(scheme.page, Some(ColorSpec::role(Color::WindowBackground)));
    }
    assert_eq!(values.card.fill.dark, ColorSpec::role(Color::Card));
    assert_eq!(values.card.fill.light, ColorSpec::role(Color::Card));
}

#[test]
fn the_xfce_toast_is_the_osd_fill_at_four_fifths_in_both_schemes() {
    let values = DrawnValues::for_design(Design::Xfce);
    for scheme in [values.dark, values.light] {
        assert_eq!(
            scheme.toast_fill(Level::Info),
            ColorSpec::role(Color::ToastOsdFill).alpha(80)
        );
        assert_eq!(
            scheme.toast_fill(Level::Failure),
            ColorSpec::role(Color::ToastErrorFill).alpha(80)
        );
    }
    assert_eq!(values.toast.pill_radius, 5);
}
