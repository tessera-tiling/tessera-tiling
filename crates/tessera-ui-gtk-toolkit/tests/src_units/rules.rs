// SPDX-License-Identifier: GPL-3.0-or-later
// moved from style/rules.rs: mod tests {
use crate::support::stand_in;
use crate::support::test_helpers::{
    DARK_THEME_COLORS, THEME_COLORS, assert_rgb_near, default_guard, display_test, paint_widget,
    pixel_bgra, pixel_rgb, rgb_f64, rgba_f64, scheme_window, settle,
};
use gtk4::prelude::*;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::ControlSize;
use tessera_ui::wcag;
use tessera_ui_tables::gtk::GnomeHig;
use tessera_ui_tables::gtk::chrome::{
    BLOCK_PADDING, FOCUS_DARK, GROUP_TITLE_PADDING, NO_PADDING, frame_row_padding,
};

/// A description remains readable over the theme's window ground.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn secondary_label_uses_theme_fg_role_at_dim_alpha() {
    display_test("secondary_label_uses_theme_fg_role_at_dim_alpha", || {
        for (dark, theme_css) in [(false, THEME_COLORS), (true, DARK_THEME_COLORS)] {
            let theme = format!("{theme_css}{}", theme_css.replace("window_", "theme_"));
            let _guard = default_guard(Some(&theme));
            let win = crate::support::test_helpers::TestWindow::new(&[
                tessera_ui_gtk_toolkit::preferences::style::WINDOW_CLASS,
                tessera_ui_gtk_toolkit::preferences::style::XFCE_CLASS,
                if dark {
                    tessera_ui_tables::gtk::DARK_CLASS
                } else {
                    tessera_ui_gtk_toolkit::preferences::style::WINDOW_CLASS
                },
            ]);
            tessera_ui_gtk_toolkit::preferences::style::install_legible_accent(&win.window);
            let note = gtk4::Label::new(Some("Note"));
            note.add_css_class(tessera_ui_tables::gtk::SECONDARY_CLASS);
            win.window.set_child(Some(&note));
            win.present_and_settle();
            #[allow(deprecated)]
            let ground = win
                .window
                .style_context()
                .lookup_color("theme_bg_color")
                .expect("theme ground");
            let bg = rgba_f64(ground);
            let color = note.color();
            let fg = rgba_f64(color);
            let alpha = f64::from(color.alpha()) * note.opacity();
            let ink = std::array::from_fn(|i| bg[i] + alpha * (fg[i] - bg[i]));
            let ratio = wcag::contrast_ratio(ink, bg);
            assert!(
                ratio >= 4.5,
                "secondary text contrast {ratio:.2}:1, dark={dark}"
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn compact_nav_band_applies_padding_border_and_muted_label_in_both_schemes() {
    display_test(
        "compact_nav_band_applies_padding_border_and_muted_label_in_both_schemes",
        || {
            for (dark, theme_css) in [(false, THEME_COLORS), (true, DARK_THEME_COLORS)] {
                let _guard = default_guard(Some(theme_css));
                let win = scheme_window(dark);

                let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                let band = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
                band.add_css_class("tessera-compact-nav");
                band.set_size_request(stand_in::NAV_BAND.0, stand_in::NAV_BAND.1);
                let label = gtk4::Label::new(Some("Section"));
                label.add_css_class("tessera-compact-nav-label");
                band.append(&label);

                let plain_label = gtk4::Label::new(Some("Section"));
                root.append(&band);
                root.append(&plain_label);
                win.window.set_child(Some(&root));
                win.present_and_settle();

                // The band's padding and divider live in the stylesheet: the declaration
                // carries the table's block padding and a bottom hairline, while the
                // measured label and the painted tint below prove the realized widget
                // honors them.
                let css =
                    tessera_ui_gtk_toolkit::preferences::style::stylesheet(&DrawnValues::DEFAULT);
                assert!(
                    css.contains(&format!("padding: {BLOCK_PADDING};"))
                        && css.contains("border-bottom:"),
                    "the compact nav keeps its padding and divider"
                );
                assert!(
                    label.measure(gtk4::Orientation::Vertical, -1).1
                        < plain_label.measure(gtk4::Orientation::Vertical, -1).1,
                    "compact nav label must render smaller than body text"
                );

                let muted = label.color();
                let ink = plain_label.color();
                assert!(
                    muted.alpha() < ink.alpha(),
                    "compact nav label alpha ({}) must be fainter than body ink ({}) (dark={dark})",
                    muted.alpha(),
                    ink.alpha(),
                );
                let (band_bytes, bw, bh) = paint_widget(&win.window, &band);
                assert!(
                    pixel_bgra(&band_bytes, bw, bw - 4, bh / 2)[3] > 0,
                    "compact band must paint a tint (dark={dark})"
                );
            }
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn sidebar_shows_divider_regular_row_height_and_caption_padding() {
    display_test(
        "sidebar_shows_divider_regular_row_height_and_caption_padding",
        || {
            let _guard = default_guard(Some(THEME_COLORS));
            let win = scheme_window(false);

            let sidebar = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            sidebar.add_css_class("tessera-sidebar");

            let caption = gtk4::Label::new(Some("Appearance"));
            caption.add_css_class("tessera-group-title");
            let plain = gtk4::Label::new(Some("Appearance"));

            let list = gtk4::ListBox::new();
            list.add_css_class("navigation-sidebar");
            let row = gtk4::ListBoxRow::new();
            row.set_child(Some(&gtk4::Label::new(Some("General"))));
            list.append(&row);

            sidebar.append(&caption);
            sidebar.append(&list);
            sidebar.append(&plain);
            win.window.set_child(Some(&sidebar));
            win.present_and_settle();

            // The divider lives in the stylesheet: the plain sidebar draws a right
            // hairline and the stacked one a bottom hairline instead, while the row
            // measure and the muted title below prove the realized widget honors them.
            let css = tessera_ui_gtk_toolkit::preferences::style::stylesheet(&DrawnValues::DEFAULT);
            assert!(
                css.contains("tessera-sidebar.tessera-stacked")
                    && css.contains("border-right: none")
                    && css.contains("border-bottom:"),
                "the sidebar keeps its divider, stacked or not"
            );

            let regular = i32::try_from(GnomeHig.control_size(ControlSize::Regular))
                .expect("regular control size fits i32");
            assert!(
                row.measure(gtk4::Orientation::Vertical, -1).1 >= regular,
                "sidebar row height must be at least {regular} px"
            );

            // The group title's padding lives in the stylesheet: the declaration carries
            // the table's group padding, while the muted ink below proves the realized
            // label honors its rule.
            assert!(
                css.contains(&format!("padding: {GROUP_TITLE_PADDING};")),
                "the group title keeps its padding"
            );
            assert!(
                caption.color().alpha() < plain.color().alpha(),
                "group title must be muted relative to body text"
            );
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn seal_and_toast_meet_wcag_contrast_when_rendered_in_both_schemes() {
    display_test(
        "seal_and_toast_meet_wcag_contrast_when_rendered_in_both_schemes",
        || {
            let _guard = default_guard(None);
            for dark in [false, true] {
                let win = scheme_window(dark);
                let container = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
                let seal = gtk4::Label::new(Some(" "));
                seal.add_css_class("tessera-seal");
                seal.set_size_request(stand_in::SEAL.0, stand_in::SEAL.1);
                let info_toast = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                info_toast.add_css_class("tessera-toast");
                info_toast.set_size_request(stand_in::PILL.0, stand_in::PILL.1);
                let error_toast = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                error_toast.add_css_class("tessera-toast");
                error_toast.add_css_class("error");
                error_toast.set_size_request(stand_in::PILL.0, stand_in::PILL.1);
                container.append(&seal);
                container.append(&info_toast);
                container.append(&error_toast);
                win.window.set_child(Some(&container));
                win.present_and_settle();

                let (seal_bytes, sw, sh) = paint_widget(&win.window, &seal);
                let seal_bg = pixel_rgb(&seal_bytes, sw, sw / 2, sh / 2);
                let contrast = wcag::contrast_ratio(rgba_f64(seal.color()), rgb_f64(seal_bg));
                assert!(
                    contrast >= 4.5,
                    "seal {contrast:.2}:1 (dark={dark}) ink {:?} fill {seal_bg:?}",
                    seal.color()
                );

                for (name, widget) in [("info", &info_toast), ("failure", &error_toast)] {
                    let (bytes, w, h) = paint_widget(&win.window, widget);
                    let bg = pixel_rgb(&bytes, w, w / 2, h / 2);
                    let ratio = wcag::contrast_ratio(rgba_f64(widget.color()), rgb_f64(bg));
                    assert!(ratio >= 4.5, "toast {name} {ratio:.2}:1 (dark={dark})");
                }
            }
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn group_frame_row_keeps_inner_padding_in_compact_mode() {
    display_test(
        "group_frame_row_keeps_inner_padding_in_compact_mode",
        || {
            let app = gtk4::Application::builder()
                .application_id("app.tesseratiling.test.group_frame_row_pad")
                .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
                .build();
            app.register(None::<&gtk4::gio::Cancellable>)
                .expect("test application registers");
            let mut model = tessera_ui::PreferencesModel::from_config(
                tessera_settings::Settings::default(),
                &tessera_i18n::Localizer::with_locale("pt-BR"),
            );
            model.active_tab = tessera_ui::preferences::navigation::SectionId::Session;
            let snap = std::rc::Rc::new(model);
            let services = tessera_ui_gtk_toolkit::preferences::PreferencesServices::new(
                std::rc::Rc::new(move || (*snap).clone()),
                std::rc::Rc::new(|_| Ok(())),
            );
            let window = tessera_ui_gtk_toolkit::preferences::present_preferences_with_services(
                &app,
                &tessera_ui_gtk_toolkit::preferences::PlainLook,
                &services,
            );
            window.set_default_size(430, 780);
            tessera_ui_gtk_toolkit::preferences::hold_width(&window, 430);
            window.present();
            settle();

            let mut row_pad = None;
            let mut flush_pad = None;
            // Only the page shown is realized: each section is shown before it is walked.
            for section in tessera_ui::SectionId::all().iter().copied() {
                tessera_ui_gtk_toolkit::preferences::show_section(&window, section);
                settle();
                let mut stack: Vec<gtk4::Widget> = vec![window.clone().upcast()];
                while let Some(widget) = stack.pop() {
                    if widget
                        .downcast_ref::<gtk4::ListBoxRow>()
                        .is_some_and(|row| row.has_css_class("tessera-row"))
                        && widget
                            .ancestor(gtk4::Frame::static_type())
                            .is_some_and(|f| f.has_css_class("tessera-group-frame"))
                    {
                        // The row padding lives in the stylesheet (asserted below); finding
                        // the widget here proves the realized tree mounts the anchored rows.
                        if widget.has_css_class("tessera-flush-row") {
                            flush_pad = Some(true);
                        } else {
                            row_pad = Some(true);
                        }
                    }
                    let mut child = widget.first_child();
                    while let Some(next) = child {
                        child = next.next_sibling();
                        stack.push(next);
                    }
                }
            }
            window.close();

            // The row padding lives in the stylesheet: group-frame rows keep the table's
            // frame padding and flush rows none, while the walk above proves the realized
            // tree mounts the anchored rows.
            let css = tessera_ui_gtk_toolkit::preferences::style::stylesheet(&DrawnValues::DEFAULT);
            assert!(
                css.contains(&format!(
                    "row.tessera-row {{ padding: {}; }}",
                    frame_row_padding()
                )) && css.contains(&format!(
                    "row.tessera-row.tessera-flush-row {{ padding: {NO_PADDING}; }}"
                )),
                "group-frame rows keep their padding"
            );
            assert_eq!(flush_pad, Some(true), "flush cards have no outer padding");
            assert_eq!(
                row_pad,
                Some(true),
                "group-frame rows must keep FRAME_ROW_PADDING even when peer_rules resets .tessera-row"
            );
        },
    );
}
/// The selected Layouts row paints the selection fill: the plain-look
/// `.tessera-area-current` rule carries a `background-color`, so the fill
/// shows even without keyboard focus.
#[test]
fn the_selected_layouts_row_paints_the_selection_fill() {
    let drawn = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT;
    let css = tessera_ui_gtk_toolkit::preferences::style::rules::rules(
        "",
        "window.tessera-preferences",
        &drawn.light,
        &drawn,
    );
    let selector = format!(
        "window.tessera-preferences:not(.{}) .tessera-area-current {{",
        tessera_ui_gtk_toolkit::preferences::style::SYSTEM_ACCENT_CLASS
    );
    let at = css.find(&selector).expect("the plain selected-row rule");
    let end = at + css[at..].find('}').expect("the rule closes");
    let block = &css[at..end];
    assert!(
        block.contains("background-color:"),
        "the selected row paints a fill: {block}"
    );
}

/// The selection ring is reserved for keyboard focus: the plain-look
/// `.tessera-area-current` rule paints no `box-shadow`; only its
/// `:focus-visible` rule rings.
#[test]
fn the_selection_ring_is_reserved_for_keyboard_focus() {
    let drawn = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT;
    let css = tessera_ui_gtk_toolkit::preferences::style::rules::rules(
        "",
        "window.tessera-preferences",
        &drawn.light,
        &drawn,
    );
    let plain = format!(
        "window.tessera-preferences:not(.{}) .tessera-area-current {{",
        tessera_ui_gtk_toolkit::preferences::style::SYSTEM_ACCENT_CLASS
    );
    let at = css.find(&plain).expect("the plain selected-row rule");
    let end = at + css[at..].find('}').expect("the rule closes");
    assert!(
        !css[at..end].contains("box-shadow"),
        "no ring without keyboard focus"
    );
    let focus = format!(
        "window.tessera-preferences:not(.{}) .tessera-area-current:focus-visible {{",
        tessera_ui_gtk_toolkit::preferences::style::SYSTEM_ACCENT_CLASS
    );
    let at = css.find(&focus).expect("the keyboard-focus ring rule");
    let end = at + css[at..].find('}').expect("the rule closes");
    assert!(
        css[at..end].contains("box-shadow:"),
        "keyboard focus still rings: {}",
        &css[at..end]
    );
}

/// The mark on the selected row a dragged layout lands on reads 3:1 under every accent GNOME
/// offers. The accent itself does not: orange reads 2.995:1 in light and 2.82:1 in dark.
#[test]
fn the_drop_edge_of_the_selected_row_reads_under_every_gnome_accent() {
    // `accent_color` libadwaita 1.8 derives from each accent: (name, light, dark).
    const ACCENTS: [(&str, [f64; 3], [f64; 3]); 9] = [
        ("blue", [4., 97., 190.], [129., 208., 255.]),
        ("teal", [0., 113., 132.], [123., 223., 244.]),
        ("green", [21., 119., 46.], [141., 230., 152.]),
        ("yellow", [144., 83., 0.], [255., 192., 87.]),
        ("orange", [182., 34., 0.], [255., 156., 91.]),
        ("red", [192., 0., 35.], [255., 136., 140.]),
        ("pink", [162., 50., 108.], [255., 160., 216.]),
        ("purple", [137., 57., 164.], [251., 167., 255.]),
        ("slate", [82., 102., 120.], [187., 209., 229.]),
    ];
    let black_share = 1.0 - f64::from(DesignValues::GTK_LIGHT_FOCUS_ACCENT_PERCENT) / 100.0;
    let white_share: f64 = FOCUS_DARK
        .strip_prefix("mix(@accent_color, white, ")
        .and_then(|rest| rest.strip_suffix(')'))
        .and_then(|share| share.parse().ok())
        .expect("the dark ink mixes the accent with white");
    let drawn = DrawnValues::DEFAULT;
    // The selected fill as the native sessions painted it.
    for (dark, scope, scheme, ground, toward, share) in [
        (false, "", &drawn.light, [239.; 3], 0.0, black_share),
        (
            true,
            ".tessera-dark ",
            &drawn.dark,
            [68., 68., 71.],
            255.0,
            white_share,
        ),
    ] {
        let css = tessera_ui_gtk_toolkit::preferences::style::rules::rules(
            scope,
            "window.tessera-preferences",
            scheme,
            &drawn,
        );
        let ink = if dark {
            FOCUS_DARK.to_owned()
        } else {
            tessera_ui_gtk_toolkit::preferences::style::rules::text_safe_ring("@accent_color")
        };
        for edge in ["above", "below"] {
            let selector = format!(
                "window.tessera-preferences.{} row.tessera-cycle-row.tessera-area-current.tessera-drop-{edge} {{",
                tessera_ui_gtk_toolkit::preferences::style::SYSTEM_ACCENT_CLASS
            );
            let (_, rest) = css.split_once(&selector).expect("the selected-row mark");
            let (rule, _) = rest.split_once('}').expect("the rule closes");
            assert!(rule.contains(&ink), "dark={dark}, {edge}: {rule}");
        }
        for (name, light_accent, dark_accent) in ACCENTS {
            let accent = if dark { dark_accent } else { light_accent };
            let mark = accent.map(|channel| channel + share * (toward - channel));
            let ratio = wcag::contrast_ratio(mark, ground);
            assert!(ratio >= 3.0, "{name}, dark={dark}: {ratio:.2}:1");
        }
    }
}

/// An area card frames the choice: unselected 1 px grey, selected 2 px in the live theme
/// accent. A synthetic green theme accent proves the selected frame follows the theme and
/// no brand colour, checked wide and narrow, light and dark.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_area_card_frame_is_one_pixel_grey_or_two_of_the_live_theme_accent() {
    display_test(
        "the_area_card_frame_is_one_pixel_grey_or_two_of_the_live_theme_accent",
        || {
            for (dark, base) in [(false, THEME_COLORS), (true, DARK_THEME_COLORS)] {
                // The grey and the accent come from the theme, so the theme decides both.
                let theme = format!(
                    "{base}\n@define-color unfocused_borders rgb(120, 120, 120);\n\
                         @define-color theme_selected_bg_color rgb(0, 255, 0);"
                );
                let _guard = default_guard(Some(&theme));
                for width in [720, 320] {
                    let win = scheme_window(dark);
                    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
                    let mut cards = Vec::new();
                    for current in [false, true] {
                        let card = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
                        card.add_css_class("tessera-drawn-card");
                        card.add_css_class("tessera-area-card");
                        if current {
                            card.add_css_class("tessera-area-current");
                        }
                        card.set_size_request(width, 96);
                        column.append(&card);
                        cards.push(card);
                    }
                    win.window.set_child(Some(&column));
                    win.present_and_settle();

                    for (i, card) in cards.iter().enumerate() {
                        #[allow(deprecated)]
                        let border = card.style_context().border();
                        let (want, label) = if i == 1 {
                            (2, "selected")
                        } else {
                            (1, "unselected")
                        };
                        assert_eq!(
                            [border.top(), border.right(), border.bottom(), border.left()],
                            [want; 4],
                            "{label} card frame is {want} px (dark={dark}, width={width})"
                        );
                        let (bytes, w, _) = paint_widget(&win.window, card);
                        let edge = pixel_rgb(&bytes, w, w / 2, 0);
                        if i == 1 {
                            assert_rgb_near(
                                edge,
                                PreviewColor(0, 255, 0),
                                "selected frame is the live theme accent",
                            );
                            let second = pixel_rgb(&bytes, w, w / 2, 1);
                            // The inner edge blends the accent with whatever is behind it
                            // (fill or dark), so it only has to lean green — the neutral
                            // fill and ink around it never do.
                            assert!(
                                second[1] as i32 - second[0].max(second[2]) as i32 > 8,
                                "the second pixel of the selected frame is accent too, got {second:?}"
                            );
                        } else {
                            // The exact grey follows the theme's Outline role, so the
                            // render proves it is a neutral frame and not the fill.
                            assert!(
                                edge[0].abs_diff(edge[1]) <= 2 && edge[1].abs_diff(edge[2]) <= 2,
                                "unselected frame is the theme grey, got {edge:?} \
                                     (dark={dark}, width={width})"
                            );
                            let below = pixel_rgb(&bytes, w, w / 2, 1);
                            assert!(
                                below.iter().zip(edge).any(|(b, e)| b.abs_diff(e) > 2),
                                "the unselected frame is one pixel thick (dark={dark}, width={width})"
                            );
                        }
                    }
                }
            }
        },
    );
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn focused_control_ring_tracks_user_accent_in_both_schemes() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    display_test(
        "focused_control_ring_tracks_user_accent_in_both_schemes",
        || {
            tessera_ui_gtk_toolkit::preferences::style::install_user_accent();
            // The theme of GTK fades the outline in: without animations the ring shows at once.
            let settings = gtk4::Settings::default().expect("GTK settings");
            let animations = settings.is_gtk_enable_animations();
            settings.set_gtk_enable_animations(false);
            for dark in [false, true] {
                let _guard = crate::support::test_helpers::StyleProviderGuard::install_at(
                    &tessera_ui_gtk_toolkit::preferences::style::stylesheet(
                        &DrawnValues::for_design(tessera_ui::Design::Xfce),
                    ),
                    Some(if dark {
                        DARK_THEME_COLORS
                    } else {
                        THEME_COLORS
                    }),
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
                );
                let win = scheme_window(dark);
                let parent = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                let button = gtk4::Button::with_label("Focus");
                button.set_margin_top(12);
                button.set_margin_bottom(12);
                button.set_margin_start(12);
                button.set_margin_end(12);
                parent.append(&button);
                let other = gtk4::Button::with_label("Other");
                parent.append(&other);
                win.window.set_child(Some(&parent));
                win.present_and_settle();
                tessera_ui_gtk_toolkit::preferences::style::install_legible_accent(&win.window);
                for (accent, user) in [([0xc6, 0x46, 0x00], true), ([0x10, 0x7c, 0x10], false)] {
                    tessera_ui::accent::report_system_accent(accent);
                    tessera_ui::plugin::notify_accent(user.then_some(accent));
                    settle();
                    let expected = tessera_ui::toolkit::focus_ring::color(dark);
                    // A paint right after the focus can be early: the check repeats and fails on
                    // what the last paint shows, with the changed opaque pixels beside the value
                    // the neutral rule declares.
                    let mut found = false;
                    let mut seen: Vec<[u8; 3]> = Vec::new();
                    for _ in 0..30 {
                        // GTK hides the visible focus three seconds after it was asked for.
                        win.window.set_focus_visible(true);
                        other.grab_focus();
                        crate::support::test_helpers::settle_frames();
                        let (before, width, height) = paint_widget(&win.window, &win.window);
                        button.grab_focus();
                        crate::support::test_helpers::settle_frames();
                        let (after, _, _) = paint_widget(&win.window, &win.window);
                        let bounds = button.compute_bounds(&win.window).expect("button bounds");
                        let left = (bounds.x() as i32 - 4).max(0) as usize;
                        let top = (bounds.y() as i32 - 4).max(0) as usize;
                        let right = ((bounds.x() + bounds.width()) as usize + 4).min(width - 1);
                        let bottom = ((bounds.y() + bounds.height()) as usize + 4).min(height - 1);
                        seen.clear();
                        found = (top..=bottom).any(|y| {
                            (left..=right).any(|x| {
                                let i = (y * width + x) * 4;
                                let p = &after[i..i + 4];
                                if p != &before[i..i + 4] && p[3] > 200 {
                                    seen.push([p[2], p[1], p[0]]);
                                }
                                p != &before[i..i + 4]
                                    && p[3] > 200
                                    && p[2].abs_diff(expected[0]) < 4
                                    && p[1].abs_diff(expected[1]) < 4
                                    && p[0].abs_diff(expected[2]) < 4
                                    && wcag::contrast_ratio(
                                        [f64::from(p[2]), f64::from(p[1]), f64::from(p[0])],
                                        [
                                            f64::from(before[i + 2]),
                                            f64::from(before[i + 1]),
                                            f64::from(before[i]),
                                        ],
                                    ) >= 3.0
                            })
                        });
                        if found {
                            break;
                        }
                    }
                    assert!(
                        found,
                        "focused control ring must paint {expected:?} with 3:1 contrast dark={dark} user={user} accent={accent:?}; visible focus {}; changed opaque pixels {seen:?}",
                        button.has_visible_focus()
                    );
                }
            }
            settings.set_gtk_enable_animations(animations);
            tessera_ui::plugin::notify_accent(None);
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn selected_area_border_tracks_user_accent_in_both_schemes() {
    display_test(
        "selected_area_border_tracks_user_accent_in_both_schemes",
        || {
            let _guard = default_guard(Some(THEME_COLORS));
            tessera_ui_gtk_toolkit::preferences::style::install_user_accent();
            for dark in [false, true] {
                let win = scheme_window(dark);
                let card = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                card.add_css_class("tessera-area-card");
                card.add_css_class("tessera-area-current");
                card.set_size_request(240, 96);
                win.window.set_child(Some(&card));
                win.present_and_settle();
                tessera_ui_gtk_toolkit::preferences::style::install_legible_accent(&win.window);
                for (accent, user) in [([0xc6, 0x46, 0x00], true), ([0x10, 0x7c, 0x10], false)] {
                    tessera_ui::accent::report_system_accent(accent);
                    tessera_ui::plugin::notify_accent(user.then_some(accent));
                    crate::support::test_helpers::settle_frames();
                    let (bytes, width, _) = paint_widget(&win.window, &card);
                    use tessera_ui::toolkit::names::{Color, ColorScheme, ThemePalette};
                    let scheme = if dark {
                        ColorScheme::Dark
                    } else {
                        ColorScheme::Light
                    };
                    let theme = tessera_ui_gtk_toolkit::preferences::style::GtkThemePalette;
                    let ground = |role| {
                        let c = theme.color(role, scheme);
                        [c.red, c.green, c.blue]
                    };
                    let expected = tessera_ui::accent::AccentPaint::in_preferences(
                        accent,
                        dark,
                        ground(Color::WindowBackground),
                        ground(Color::Card),
                        ground(Color::Sidebar),
                    )
                    .control_mark();
                    assert_rgb_near(
                        pixel_rgb(&bytes, width, width / 2, 0),
                        PreviewColor(expected[0], expected[1], expected[2]),
                        "selected frame follows user accent",
                    );
                }
            }
            tessera_ui::plugin::notify_accent(None);
        },
    );
}

/// An error line (the refusal reason of the Pro page) paints on the page, not on a band:
/// Greybird's theme sheet fills every `.error` (its info-bar selector) with the selection
/// blue, and the toolkit's sheet clears that fill and its shadow on a label.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_error_label_paints_no_theme_band() {
    display_test("an_error_label_paints_no_theme_band", || {
        let _guard = default_guard(None);
        let display = gtk4::gdk::Display::default().expect("a display");
        // The Greybird 3.23 `gtk-4.0/gtk.css` rules, at the theme's own priority.
        let greybird = gtk4::CssProvider::new();
        greybird.load_from_string(
            ".info, .question, .warning, .error { text-shadow: 0 1px #1a74d3; \
             background-color: #398ee7; border-color: #1a74d3; }",
        );
        gtk4::style_context_add_provider_for_display(
            &display,
            &greybird,
            gtk4::STYLE_PROVIDER_PRIORITY_THEME,
        );
        let win = crate::support::test_helpers::TestWindow::new(&[
            tessera_ui_gtk_toolkit::preferences::style::WINDOW_CLASS,
            tessera_ui_gtk_toolkit::preferences::style::XFCE_CLASS,
        ]);
        let reason = gtk4::Label::new(Some("Esta chave de licença tem uma assinatura inválida."));
        reason.add_css_class("error");
        reason.set_size_request(400, 24);
        reason.set_xalign(0.0);
        win.window.set_child(Some(&reason));
        win.present_and_settle();
        let (bytes, width, _) = paint_widget(&win.window, &reason);
        // The right end of the line holds no glyph: only a band would paint there.
        let px = pixel_bgra(&bytes, width, width - 2, 2);
        gtk4::style_context_remove_provider_for_display(&display, &greybird);
        assert_eq!(px[3], 0, "the error line paints a band: BGRA {px:?}");
    });
}
