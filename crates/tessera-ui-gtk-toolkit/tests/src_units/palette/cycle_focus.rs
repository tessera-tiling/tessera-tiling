// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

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
                        "{name} focus ring at ({sample_x},{sample_y}), bounds {bounds:?}, dark={dark}, adwaita={adwaita}"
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
