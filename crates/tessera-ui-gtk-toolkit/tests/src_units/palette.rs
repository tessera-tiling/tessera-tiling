// SPDX-License-Identifier: GPL-3.0-or-later
// moved from style/palette.rs: mod tests {
use crate::support::stand_in;
use crate::support::test_helpers::{
    StyleProviderGuard, TestWindow, assert_rgb_near, assert_rgba_near, custom_drawn, display_test,
    paint_widget, pixel_rgb, resolved, scheme_window, settle_frames,
};
use gtk4::prelude::*;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::names::{Color, ColorSpec};
use tessera_ui_gtk_toolkit::preferences::style::palette::{
    Palette, gtk_color_name, probe_theme_color,
};
use tessera_ui_gtk_toolkit::preferences::style::{
    WINDOW_CLASS, XFCE_CLASS, install_user_accent, stylesheet, use_system_accent,
};
use tessera_ui_tables::gtk::{DARK_CLASS, GnomeHig};

#[test]
fn banner_titles_are_semibold_and_info_uses_the_accent() {
    let drawn = custom_drawn();
    let css = stylesheet(&drawn);
    for (dark, scheme) in [(false, &drawn.light), (true, &drawn.dark)] {
        let palette = Palette::new(scheme, dark);
        assert!(css.contains(&format!(
            ".tessera-banner-info .tessera-notice-icon {{ color: {};",
            palette.accent
        )));
    }
    for selector in [
        ".tessera-banner label.tessera-banner-title",
        ".tessera-banner > box > label:first-child",
    ] {
        let rule = css
            .split_once(selector)
            .unwrap()
            .1
            .split_once('}')
            .unwrap()
            .0;
        assert!(rule.contains("font-weight: 600;"));
    }
}

#[test]
fn outline_uses_gtk_unfocused_borders() {
    assert_eq!(gtk_color_name(Color::Outline), Some("unfocused_borders"));
    assert_eq!(gtk_color_name(Color::Separator), Some("borders"));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn custom_drawn_colors_apply_to_toast_and_seal_in_both_schemes() {
    display_test(
        "custom_drawn_colors_apply_to_toast_and_seal_in_both_schemes",
        || {
            let drawn = custom_drawn();
            for (dark, scheme) in [(false, &drawn.light), (true, &drawn.dark)] {
                // The theme in force names the colours the rules take: the test's theme
                // defines them as the platform's table does for this scheme.
                let theme = format!(
                    "@define-color error_color {};\n@define-color window_fg_color {};\n",
                    GnomeHig::spec_css(ColorSpec::role(Color::Danger), dark),
                    GnomeHig::spec_css(ColorSpec::role(Color::Text), dark),
                );
                let css = format!(
                    "{theme}{}\n{}",
                    stylesheet(&drawn),
                    GnomeHig.chrome_stylesheet()
                );
                let _guard = StyleProviderGuard::install_with_theme(&css, None);
                let win = scheme_window(dark);
                let container = gtk4::Box::new(gtk4::Orientation::Vertical, 6);

                let toast_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                toast_box.add_css_class("tessera-toast");
                toast_box.set_size_request(stand_in::PILL.0, stand_in::PILL.1);
                let toast_label = gtk4::Label::new(Some(" "));
                toast_box.append(&toast_label);

                let error_toast = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                error_toast.add_css_class("tessera-toast");
                error_toast.add_css_class("error");
                error_toast.set_size_request(stand_in::PILL.0, stand_in::PILL.1);

                let seal = gtk4::Label::new(Some(" "));
                seal.add_css_class("tessera-seal");
                seal.set_size_request(stand_in::SEAL.0, stand_in::SEAL.1);

                let banner = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                banner.add_css_class("tessera-banner");
                banner.add_css_class("tessera-banner-info");
                let icon = gtk4::Image::from_icon_name("dialog-information-symbolic");
                icon.add_css_class("tessera-notice-icon");
                banner.append(&icon);
                banner.set_size_request(stand_in::PILL.0, stand_in::PILL.1);

                for child in [
                    toast_box.upcast_ref::<gtk4::Widget>(),
                    error_toast.upcast_ref(),
                    seal.upcast_ref(),
                    banner.upcast_ref(),
                ] {
                    container.append(child);
                }
                win.window.set_child(Some(&container));
                win.present_and_settle();

                assert_rgba_near(
                    toast_box.color(),
                    resolved(scheme.toast.text, dark),
                    "toast text color",
                );
                let (bytes, w, h) = paint_widget(&win.window, &toast_box);
                assert_rgb_near(
                    pixel_rgb(&bytes, w, w / 2, h / 2),
                    resolved(scheme.toast_fill(Level::Info), dark),
                    "info toast background",
                );

                let (bytes, w, h) = paint_widget(&win.window, &error_toast);
                assert_rgb_near(
                    pixel_rgb(&bytes, w, w / 2, h / 2),
                    resolved(scheme.toast_fill(Level::Failure), dark),
                    "failure toast background",
                );

                assert_rgba_near(
                    seal.color(),
                    resolved(scheme.accent_soft_ink, dark),
                    "seal foreground",
                );
                let (bytes, w, h) = paint_widget(&win.window, &seal);
                // The texture is premultiplied: a translucent fill reads as colour x alpha.
                let soft = GnomeHig::resolve(scheme.accent_soft, dark);
                let premultiplied =
                    |v: u8| (f32::from(v) * f32::from(soft.alpha_percent) / 100.0).round() as u8;
                assert_rgb_near(
                    pixel_rgb(&bytes, w, w / 2, h / 2),
                    PreviewColor(
                        premultiplied(soft.red),
                        premultiplied(soft.green),
                        premultiplied(soft.blue),
                    ),
                    "seal background",
                );

                assert_rgba_near(
                    icon.color(),
                    resolved(ColorSpec::role(Color::Accent), dark),
                    "information icon",
                );
                assert!(css.contains(".tessera-banner.tessera-status-line"));
            }
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn system_accent_opts_out_of_plain_switch_accent_and_sidebar_divider() {
    display_test(
        "system_accent_opts_out_of_plain_switch_accent_and_sidebar_divider",
        || {
            let drawn = custom_drawn();
            // The brand is the default accent of GTK too, so recolour it: the two switches
            // then tell apart.
            let custom_accent = PreviewColor(0, 255, 0);
            let brand = GnomeHig::spec_css(ColorSpec::role(Color::Accent), false);
            let _guard = StyleProviderGuard::install_with_theme(
                &stylesheet(&drawn).replace(&brand, "#00ff00"),
                None,
            );

            let build = |adw: bool| {
                let win = TestWindow::new(&[WINDOW_CLASS]);
                if adw {
                    use_system_accent(&win.window);
                }
                let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
                let sidebar = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                sidebar.add_css_class("tessera-sidebar");
                sidebar.set_size_request(stand_in::SIDEBAR.0, stand_in::SIDEBAR.1);

                let switch = gtk4::Switch::new();
                switch.set_active(true);
                switch.set_halign(gtk4::Align::Start);
                switch.set_valign(gtk4::Align::Start);

                row.append(&sidebar);
                row.append(&switch);
                win.window.set_child(Some(&row));
                win.present_and_settle();
                (win, sidebar, switch)
            };

            let (plain_win, _plain_sidebar, plain_switch) = build(false);
            let (adw_win, _adw_sidebar, adw_switch) = build(true);

            // The divider lives in the stylesheet and leaves the system accent alone:
            // the plain sidebar draws a right hairline outside the system-accent
            // scope, while the painted switches below prove the realized widgets
            // honor their rules.
            let css = stylesheet(&custom_drawn());
            assert!(
                css.contains(tessera_ui_gtk_toolkit::preferences::style::SYSTEM_ACCENT_CLASS)
                    && css.contains(".tessera-sidebar")
                    && css.contains("border-right:"),
                "the sidebar keeps its divider outside the system accent"
            );

            let has_custom_accent = |win: &TestWindow, switch: &gtk4::Switch| {
                let (bytes, ..) = paint_widget(&win.window, switch);
                bytes.as_chunks::<4>().0.iter().any(|px| {
                    px[3] > 200
                        && px[2].abs_diff(custom_accent.0) <= 4
                        && px[1].abs_diff(custom_accent.1) <= 4
                        && px[0].abs_diff(custom_accent.2) <= 4
                })
            };
            assert!(
                has_custom_accent(&plain_win, &plain_switch),
                "plain checked switch must render the custom brand color"
            );
            assert!(
                !has_custom_accent(&adw_win, &adw_switch),
                "system-accent switch must not use the plain brand override"
            );
        },
    );
}

#[test]
fn control_rules_take_the_platform_accent_and_leave_the_brand_to_the_marks() {
    let palette = Palette::new(&custom_drawn().light, false);
    let rules = palette.control_rules();
    assert_ne!(
        palette.control, palette.accent,
        "the accent of a control is the theme's, not the brand"
    );
    let focus = GnomeHig.color(Color::Focus);
    for (selector, color) in [
        ("focus-visible", focus.as_str()),
        ("layout-card:selected", palette.control.as_str()),
    ] {
        assert!(
            rules
                .lines()
                .any(|line| line.contains(selector) && line.contains(color)),
            "{selector} must paint the platform accent"
        );
    }
    assert!(
        !rules.contains(&palette.accent),
        "no control rule paints the brand teal"
    );
}

/// Each verdict band is filled with the core's verdict fill of its level, resolved per scheme:
/// never the theme's saturated success or error colour, and never the light fill in the dark
/// scheme, where a plain theme's fallback window colour stays light.
#[test]
fn verdict_fill_is_the_core_verdict_fill_in_both_schemes() {
    let drawn = custom_drawn();
    for (dark, scheme) in [(false, &drawn.light), (true, &drawn.dark)] {
        let palette = Palette::new(scheme, dark);
        assert_eq!(
            palette.verdict_success,
            GnomeHig::spec_css(scheme.verdict_fill(Level::Success), dark),
            "dark={dark}: success verdict fill"
        );
        assert_eq!(
            palette.verdict_danger,
            GnomeHig::spec_css(scheme.verdict_fill(Level::Failure), dark),
            "dark={dark}: failure verdict fill"
        );
        assert_eq!(
            palette.verdict_ink,
            GnomeHig::spec_css(ColorSpec::role(Color::Text), dark),
            "dark={dark}: verdict ink is the text ink of the fill's scheme"
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn verdict_fills_core_accent_soft_while_chips_follow_system_accent() {
    display_test(
        "verdict_fills_core_accent_soft_while_chips_follow_system_accent",
        || {
            let drawn = custom_drawn();
            // A light theme in force: the dark scheme must still paint its own fill.
            let _guard = StyleProviderGuard::install_with_theme(
                &stylesheet(&drawn),
                Some(
                    "@define-color accent_bg_color #0000ff;\n\
                     @define-color accent_color #0000ff;\n\
                     @define-color window_bg_color #ffffff;\n\
                     @define-color success_color #00ff00;\n\
                     @define-color error_color #ff0000;\n",
                ),
            );
            for (dark, scheme) in [(false, &drawn.light), (true, &drawn.dark)] {
                let classes: &[&str] = if dark {
                    &[WINDOW_CLASS, DARK_CLASS]
                } else {
                    &[WINDOW_CLASS]
                };
                let win = TestWindow::new(classes);
                use_system_accent(&win.window);
                let content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                let success = gtk4::Label::new(Some("success"));
                success.add_css_class("tessera-verdict");
                success.add_css_class("tessera-verdict-success");
                success.set_size_request(40, 40);
                let failure = gtk4::Label::new(Some("failure"));
                failure.add_css_class("tessera-verdict");
                failure.set_size_request(40, 40);
                let chip = gtk4::Label::new(Some("chip"));
                chip.add_css_class("tessera-pill-effect");
                content.append(&success);
                content.append(&failure);
                content.append(&chip);
                win.window.set_child(Some(&content));
                win.present_and_settle();
                // The texture is premultiplied: a translucent fill reads as colour x alpha.
                let expected = |level: Level| {
                    let fill = GnomeHig::resolve(scheme.verdict_fill(level), dark);
                    let premultiplied = |v: u8| {
                        (f32::from(v) * f32::from(fill.alpha_percent) / 100.0).round() as u8
                    };
                    PreviewColor(
                        premultiplied(fill.red),
                        premultiplied(fill.green),
                        premultiplied(fill.blue),
                    )
                };
                let (bytes, w, h) = paint_widget(&win.window, &success);
                assert_rgb_near(
                    pixel_rgb(&bytes, w, 1, h / 2),
                    expected(Level::Success),
                    &format!("dark={dark}: success verdict is the core verdict fill"),
                );
                let (bytes, w, h) = paint_widget(&win.window, &failure);
                assert_rgb_near(
                    pixel_rgb(&bytes, w, 1, h / 2),
                    expected(Level::Failure),
                    &format!("dark={dark}: failure verdict is the core verdict fill"),
                );
                assert_rgba_near(
                    success.color(),
                    resolved(ColorSpec::role(Color::Text), dark),
                    &format!("dark={dark}: verdict ink"),
                );
                if !dark {
                    assert_rgba_near(chip.color(), PreviewColor(0, 0, 255), "chip ink");
                }
            }
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn cycle_and_add_focus_rings_use_the_custom_accent() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    display_test("cycle_and_add_focus_rings_use_the_custom_accent", || {
        let _guard = StyleProviderGuard::install_at(
            &stylesheet(&custom_drawn()),
            Some(
                "@define-color accent_color #0066ff;\n@define-color accent_bg_color #0066ff;\nrow.tessera-cycle-row, button.tessera-add-row { transition: none; }",
            ),
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
        install_user_accent();
        tessera_ui::plugin::notify_accent(Some([0x7b, 0x3f, 0xb3]));
        for (dark, adwaita) in [(false, false), (true, false), (false, true), (true, true)] {
            let win = scheme_window(dark);
            if adwaita {
                use_system_accent(&win.window);
            }
            let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            let list = gtk4::ListBox::new();
            let row = gtk4::ListBoxRow::new();
            row.set_size_request(stand_in::ROW.0, stand_in::ROW.1);
            row.add_css_class("tessera-cycle-row");
            row.set_child(Some(&gtk4::Label::new(Some("First layout"))));
            list.append(&row);
            let add = gtk4::Button::with_label("Add layout");
            add.add_css_class("tessera-add-row");
            column.append(&list);
            column.append(&add);
            win.window.set_child(Some(&column));
            win.present_and_settle();
            let [r, g, b] = tessera_ui::toolkit::focus_ring::color(dark);
            for (name, widget) in [
                ("cycle", row.upcast_ref::<gtk4::Widget>()),
                ("add", add.upcast_ref::<gtk4::Widget>()),
            ] {
                assert!(widget.grab_focus(), "{name} takes focus");
                win.window.set_focus_visible(true);
                settle_frames();
                assert!(widget.has_visible_focus(), "{name} has visible focus");
                let bounds = widget
                    .compute_bounds(&win.window)
                    .expect("focused widget is in the window");
                let (pixels, width, _) = paint_widget(&win.window, &win.window);
                let sample_x = bounds.x().floor() as usize + 1;
                let sample_y = (bounds.y() + bounds.height() / 2.0).floor() as usize;
                let sample = pixel_rgb(&pixels, width, sample_x, sample_y);
                if sample != [r, g, b] {
                    let from = sample_x.saturating_sub(1);
                    let to = (sample_x + 4).min(width);
                    eprintln!(
                        "{name} ring x={from}..{to} at y={sample_y}: {:?}",
                        (from..to)
                            .map(|x| pixel_rgb(&pixels, width, x, sample_y))
                            .collect::<Vec<_>>()
                    );
                    let paintable = gtk4::WidgetPaintable::new(Some(&win.window));
                    let snapshot = gtk4::Snapshot::new();
                    paintable.snapshot(
                        &snapshot,
                        f64::from(win.window.width()),
                        f64::from(win.window.height()),
                    );
                    let node = snapshot.to_node().expect("focused window paints");
                    let texture = win
                        .window
                        .native()
                        .and_then(|native| native.renderer())
                        .expect("window renderer")
                        .render_texture(node, None);
                    let path = format!(
                        "/tmp/tessera-focus-ring-{}-{name}-{dark}-{adwaita}.png",
                        std::process::id()
                    );
                    eprintln!(
                        "focused window capture {path}: {:?}",
                        texture.save_to_png(&path)
                    );
                }
                assert_rgb_near(
                    sample,
                    PreviewColor(r, g, b),
                    &format!(
                        "{name} focus ring at ({sample_x},{sample_y}), bounds {bounds:?}, dark={dark}, adwaita={adwaita}; neutral ring [{r}, {g}, {b}]"
                    ),
                );
            }
        }
        tessera_ui::plugin::notify_accent(None);
    });
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn system_accent_paints_add_row_in_theme_accent_and_cycle_row_without_ring() {
    display_test(
        "system_accent_paints_add_row_in_theme_accent_and_cycle_row_without_ring",
        || {
            // The window's stylesheet sits where `scheme::install` puts it, under the legible
            // accent (APPLICATION + 2): at that priority, a guard added after the display's one
            // legible provider (made by an earlier test of the process) would shadow it.
            // The theme animates a row's own focus outline in from outside the row; without the
            // transition it stands at its resting place, inside, when the row is painted.
            let _guard = StyleProviderGuard::install_at(
                &stylesheet(&custom_drawn()),
                Some(
                    "@define-color accent_bg_color #00ff00;\n\
                     @define-color accent_color #00ff00;\n\
                     row.tessera-cycle-row { transition: none; }\n",
                ),
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
            );
            let win = TestWindow::new(&[WINDOW_CLASS]);
            use_system_accent(&win.window);
            let content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            let add = gtk4::Button::with_label("Adicionar layout");
            add.add_css_class("tessera-add-row");
            let list = gtk4::ListBox::new();
            let row = gtk4::ListBoxRow::new();
            row.set_size_request(stand_in::ROW.0, stand_in::ROW.1);
            // A ring is a shadow outside the row's box: the margin keeps it inside the list's
            // paint, where `painted_around` sees it.
            row.set_margin_top(4);
            row.set_margin_bottom(4);
            row.set_margin_start(4);
            row.set_margin_end(4);
            row.add_css_class("tessera-cycle-row");
            row.set_child(Some(&gtk4::Label::new(Some("layout"))));
            list.append(&row);
            content.append(&add);
            content.append(&list);
            win.window.set_child(Some(&content));
            win.present_and_settle();
            // The pixels around the row that change when it becomes the current row and then
            // takes the keyboard focus: a ring that marks either one is among them.
            let painted_around = || {
                row.remove_css_class("tessera-area-current");
                add.grab_focus();
                settle_frames();
                let (rest, ..) = paint_widget(&win.window, list.upcast_ref::<gtk4::Widget>());
                row.add_css_class("tessera-area-current");
                settle_frames();
                row.grab_focus();
                win.window.set_focus_visible(true);
                settle_frames();
                assert!(
                    row.has_visible_focus(),
                    "cycle row is keyboard-focused for the focus-ring check"
                );
                let (focused, width, _) =
                    paint_widget(&win.window, list.upcast_ref::<gtk4::Widget>());
                let inside = row.compute_bounds(&list).expect("the row is in the list");
                rest.as_chunks::<4>()
                    .0
                    .iter()
                    .zip(focused.as_chunks::<4>().0)
                    .enumerate()
                    .filter(|(at, (before, after))| {
                        let pixel = gtk4::graphene::Point::new(
                            (at % width) as f32 + 0.5,
                            (at / width) as f32 + 0.5,
                        );
                        before != after && !inside.contains_point(&pixel)
                    })
                    .count()
            };
            assert_eq!(
                painted_around(),
                0,
                "system accent: the current cycle row must not draw a ring around itself"
            );
            let accent = tessera_ui::accent::painted_accent([0, 255, 0], false);
            // The ground is the card colour of the core's own table, not the palette of the
            // crate under test.
            let [r, g, b] =
                tessera_ui::accent::AccentPaint::new(accent, false, Color::Card.srgb(false)).text();
            let label = add.first_child().expect("add-row label");
            assert_rgba_near(label.color(), PreviewColor(r, g, b), "add-row ink");
            // The user's accent rings the current area from a provider of its own.
            install_user_accent();
            tessera_ui::plugin::notify_accent(Some([0x33, 0x66, 0x99]));
            settle_frames();
            let around = painted_around();
            tessera_ui::plugin::notify_accent(None);
            assert_eq!(
                around, 0,
                "user accent: the current cycle row must not draw a ring around itself"
            );
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn sidebar_row_and_result_button_show_focus_ring_without_transition_delay() {
    display_test(
        "sidebar_row_and_result_button_show_focus_ring_without_transition_delay",
        || {
            let drawn = custom_drawn();
            let _guard = StyleProviderGuard::install_with_theme(&stylesheet(&drawn), None);

            let win = TestWindow::new(&[WINDOW_CLASS, XFCE_CLASS]);
            let sidebar = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
            sidebar.add_css_class("tessera-sidebar");

            let list = gtk4::ListBox::new();
            list.add_css_class("navigation-sidebar");
            let row = gtk4::ListBoxRow::new();
            row.set_size_request(stand_in::ROW.0, stand_in::ROW.1);
            let row_label = gtk4::Label::new(Some("General"));
            row.set_child(Some(&row_label));
            list.append(&row);

            let results = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            results.add_css_class("navigation-results");
            let result_btn = gtk4::Button::with_label("Shortcut");
            result_btn.set_size_request(stand_in::ROW.0, stand_in::ROW.1);
            results.append(&result_btn);

            sidebar.append(&list);
            sidebar.append(&results);
            win.window.set_child(Some(&sidebar));
            win.present_and_settle();
            let before_row = paint_widget(&win.window, &row).0;
            row.grab_focus();
            win.window.set_focus_visible(true);
            settle_frames();
            assert!(row.has_visible_focus());
            let (bytes, ..) = paint_widget(&win.window, &row);
            let changed = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .zip(before_row.as_chunks::<4>().0.iter())
                .filter(|(after, before)| {
                    after
                        .iter()
                        .zip(*before)
                        .any(|(after, before)| after.abs_diff(*before) > 8)
                })
                .count();
            assert!(
                changed >= 8,
                "focused sidebar row must render its focus ring immediately (changed={changed})"
            );
            let before_button = paint_widget(&win.window, &result_btn).0;

            result_btn.grab_focus();
            win.window.set_focus_visible(true);
            settle_frames();
            assert!(result_btn.has_visible_focus());
            let (bytes, ..) = paint_widget(&win.window, &result_btn);
            let changed = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .zip(before_button.as_chunks::<4>().0.iter())
                .filter(|(after, before)| {
                    after
                        .iter()
                        .zip(*before)
                        .any(|(after, before)| after.abs_diff(*before) > 8)
                })
                .count();
            assert!(
                changed >= 8,
                "focused result button must render its focus ring immediately (changed={changed})"
            );
        },
    );
}

/// The first read happens while a card is drawn. A stylesheet it added to the display would make
/// GTK free the style of the window it is drawing.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn reading_a_theme_colour_adds_no_style_to_other_widgets() {
    display_test(
        "reading_a_theme_colour_adds_no_style_to_other_widgets",
        || {
            let other = gtk4::Label::new(None);
            let before = other.color();
            assert!(
                probe_theme_color(Color::Accent).is_some(),
                "the theme names its accent"
            );
            other.add_css_class("tessera-probe-Accent");
            assert_eq!(other.color(), before);
        },
    );
}
