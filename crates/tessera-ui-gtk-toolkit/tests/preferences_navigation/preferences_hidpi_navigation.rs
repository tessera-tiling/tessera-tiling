// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use support::{OpenPreferences, settle_until, sidebar, sidebar_rows, walk};

/// Opens the plain look with Xft.dpi at 96 x `dpi_scale` (set absolute: tests share the
/// settings) and runs `check`; the host's value is restored after.
fn at_scale(dpi_scale: i32, check: fn(&OpenPreferences)) {
    gtk4::test_synced(move || {
        let _exclusive = support::exclusive();
        let settings = gtk4::Settings::default().expect("GTK settings");
        let _restore = support::RestoreDpi::set(&settings, 96 * 1024 * dpi_scale);
        let open = OpenPreferences::builder(Rc::new(PlainLook))
            .id("preferences_hidpi_navigation")
            .open();
        let window = &open.window;
        settle_until("the window to be mapped", || window.is_mapped());
        support::settle_for(30, std::time::Duration::from_millis(10));
        // The new DPI lays the window out again in its next frame, not in the main loop.
        support::pump_frames(window, 2);
        check(&open);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_failing_check_restores_the_text_scale() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        let settings = gtk4::Settings::default().expect("GTK settings");
        let before = settings.gtk_xft_dpi();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _restore = support::RestoreDpi::set(&settings, before * 2);
            panic!("simulated check failure");
        }));
        assert!(outcome.is_err());
        assert_eq!(settings.gtk_xft_dpi(), before);
    });
}

fn name_labels(window: &gtk4::ApplicationWindow) -> Vec<gtk4::Label> {
    sidebar_rows(&sidebar(window.upcast_ref()))
        .iter()
        .map(|row| {
            row.child()
                .and_then(|row_box| row_box.last_child())
                .and_then(|pill| pill.prev_sibling())
                .and_downcast::<gtk4::Label>()
                .expect("the row holds the name label before its badge pill")
        })
        .collect()
}

/// A word of a section name is never split across lines: each one fits the label's width.
fn assert_no_split_words(open: &OpenPreferences) {
    let split: Vec<String> = name_labels(&open.window)
        .iter()
        .flat_map(|label| {
            let width = label.width();
            label
                .text()
                .split_whitespace()
                .filter(|word| label.create_pango_layout(Some(word)).pixel_size().0 > width)
                .map(|word| format!("'{word}' in a label {width} px wide"))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(split.is_empty(), "words broken inside the nav: {split:?}");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn nav_words_stay_whole_at_twice_the_text_scale() {
    at_scale(2, assert_no_split_words);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn nav_words_stay_whole_at_the_normal_scale() {
    at_scale(1, assert_no_split_words);
}

fn assert_placeholder_clear_of_hint(open: &OpenPreferences) {
    let root = open.window.clone().upcast::<gtk4::Widget>();
    let search = support::find_widget(&root, &|w| w.widget_name() == "navigation-search")
        .expect("the search field");
    let hint = support::find_widget(&root, &|w| w.has_css_class("tessera-kbd")).expect("the hint");
    let mut placeholder = None;
    walk(&search, &mut |w| {
        if let Some(label) = w.downcast_ref::<gtk4::Label>() {
            placeholder = Some(label.clone());
        }
    });
    let placeholder = placeholder.expect("the placeholder label");
    // The label spans the field; its glyphs end after the laid out text.
    let right = placeholder
        .compute_bounds(&root)
        .map(|b| b.x() + placeholder.layout().pixel_size().0 as f32)
        .expect("placeholder bounds");
    let left = hint.compute_bounds(&root).expect("hint bounds").x();
    assert!(
        right <= left + 0.5,
        "the placeholder ends at {right} px, under the hint that starts at {left} px"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn search_placeholder_clears_the_hint_at_twice_the_text_scale() {
    at_scale(2, assert_placeholder_clear_of_hint);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn search_placeholder_clears_the_hint_at_the_normal_scale() {
    at_scale(1, assert_placeholder_clear_of_hint);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn window_title_is_not_cut_at_twice_the_text_scale() {
    at_scale(2, |open| {
        let titlebar = open.window.titlebar().expect("the window has a title bar");
        let mut cut = Vec::new();
        walk(&titlebar, &mut |w| {
            if let Some(label) = w.downcast_ref::<gtk4::Label>()
                && label.has_css_class("title")
                && label.layout().is_ellipsized()
            {
                cut.push(label.text().to_string());
            }
        });
        assert!(cut.is_empty(), "title cut short: {cut:?}");
    });
}

/// The pixels of `widget` as the window's renderer paints it: (BGRA bytes, width, height).
fn paint(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> (Vec<u8>, usize, usize) {
    use gtk4::gdk::prelude::PaintableExt;
    let (w, h) = (widget.width(), widget.height());
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(widget)).snapshot(&snapshot, f64::from(w), f64::from(h));
    let node = snapshot.to_node().expect("the widget drew a render node");
    let texture = window
        .native()
        .and_then(|native| native.renderer())
        .expect("a renderer")
        // The viewport is the widget's own box: `None` crops to the node's bounds, which start
        // inside the widget (its margins) and shift every pixel against `compute_bounds`.
        .render_texture(
            &node,
            Some(&gtk4::graphene::Rect::new(0.0, 0.0, w as f32, h as f32)),
        );
    let (tw, th) = (texture.width() as usize, texture.height() as usize);
    let mut bytes = vec![0u8; tw * th * 4];
    texture.download(&mut bytes, tw * 4);
    (bytes, tw, th)
}

/// The GTK theme's text-safe focus token in a BGRA pixel.
fn is_ring(px: &[u8], color: [u8; 3]) -> bool {
    px[2].abs_diff(color[0]) < 8 && px[1].abs_diff(color[1]) < 8 && px[0].abs_diff(color[2]) < 8
}

/// The focus role resolved by the core in the current scheme.
#[allow(deprecated)]
fn focus_color(widget: &gtk4::Widget) -> [u8; 3] {
    let dark = widget.root().is_some_and(|root| {
        root.upcast_ref::<gtk4::Widget>()
            .has_css_class("tessera-dark")
    });
    let color = widget
        .style_context()
        .lookup_color("accent_color")
        .expect("the GTK theme names its focus accent");
    // GTK resolves the accent to black when the session's settings portal has no accent-color;
    // black ink would match every transparent pixel of the paint.
    assert_ne!(
        [color.red(), color.green(), color.blue()],
        [0.0; 3],
        "the session's settings portal provides an accent color"
    );
    tessera_ui::toolkit::focus_ring::color(dark)
}

/// The window opens with the ring off; once a key is used (`set_focus_visible`) the initial row
/// paints it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn initial_section_paints_its_focus_ring_once_the_keyboard_is_used() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    at_scale(2, |open| {
        let focus =
            gtk4::prelude::GtkWindowExt::focus(&open.window).expect("the window holds a focus");
        assert!(
            focus.is::<gtk4::ListBoxRow>(),
            "the focus starts on a nav row, not {focus:?}"
        );
        assert!(
            !focus.has_visible_focus(),
            "the window opens without a ring"
        );
        open.window.set_focus_visible(true);
        support::settle_for(30, std::time::Duration::from_millis(10));
        assert!(focus.has_visible_focus(), "the initial row shows the ring");
        let (bytes, width, height) = paint(&open.window, &focus);
        let color = focus_color(&focus);
        let ring = bytes.chunks(4).filter(|p| is_ring(p, color)).count();
        assert!(
            ring > 50,
            "ring pixels painted: {ring}; expected color {color:?}, neutral focus {:?}; midline BGRA {:?}; size {width}x{height}",
            tessera_ui::toolkit::focus_ring::color(open.window.has_css_class("tessera-dark")),
            (0..width.min(24))
                .map(|x| &bytes[((height / 2 * width + x) * 4)..][..4])
                .collect::<Vec<_>>()
        );
    });
}

/// GTK flags every ancestor of the focused widget `:focus-visible` too: only the row draws the
/// ring, not the list, the scrolled window and the sidebar column around it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn only_the_focused_row_draws_the_ring() {
    at_scale(2, |open| {
        let row =
            gtk4::prelude::GtkWindowExt::focus(&open.window).expect("the window holds a focus");
        open.window.set_focus_visible(true);
        support::settle_for(30, std::time::Duration::from_millis(10));
        // The sidebar column: list -> viewport -> scrolled window -> column.
        let column = row
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_then(|scrolled| scrolled.parent())
            .expect("the sidebar column");
        let bounds = row
            .compute_bounds(&column)
            .expect("row bounds in the column");
        let color = focus_color(&row);
        let (bytes, w, h) = paint(&open.window, &column);
        let (x0, y0) = (bounds.x() as usize, bounds.y() as usize);
        let (x1, y1) = (x0 + bounds.width() as usize, y0 + bounds.height() as usize);
        // The ring sits inside the row; a margin of 4 px keeps its anti-aliasing out of the count.
        let stray = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let near_row = x + 4 >= x0 && x <= x1 + 4 && y + 4 >= y0 && y <= y1 + 4;
                !near_row && is_ring(&bytes[(y * w + x) * 4..][..4], color)
            })
            .count();
        assert_eq!(stray, 0, "ring pixels outside the focused row");
    });
}
