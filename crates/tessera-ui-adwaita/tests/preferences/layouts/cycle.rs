// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::edit::ControlId;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_gallery_lists_the_cycle_in_order() {
    each_page(|page| {
        assert_eq!(
            page.card_titles(),
            [
                en("ui-layout-tall"),
                en("ui-layout-wide"),
                en("ui-layout-maximized"),
                en("ui-layout-column")
            ]
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_layout_in_use_is_marked_in_text() {
    each_page(|page| {
        assert_eq!(page.cards_in_use(), vec![1], "only Wide is in use");
        assert_eq!(
            page.preview_title(),
            en("ui-layout-wide"),
            "the preview starts on it"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn selecting_a_layout_changes_only_the_preview() {
    each_page(|page| {
        assert_eq!(page.preview_title(), en("ui-layout-wide"));
        page.select(2);
        assert_eq!(page.preview_title(), en("ui-layout-maximized"));
        assert_eq!(
            page.cards_in_use(),
            vec![1],
            "the layout in use is unchanged"
        );
        assert!(page.emitted.borrow().is_empty(), "{:?}", page.emitted);
        assert!(
            page.use_button().is_some_and(|button| button.is_visible()),
            "Maximized can be used"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn using_the_layout_keeps_the_order_of_the_cycle() {
    each_page(|page| {
        page.select(0);
        page.use_button().expect("Tall can be used").emit_clicked();
        settle();
        assert_eq!(
            page.emitted.borrow().as_slice(),
            [PreferencesChange::SelectLayout(LayoutId::Tall)]
        );
        assert_eq!(
            page.card_titles(),
            [
                en("ui-layout-tall"),
                en("ui-layout-wide"),
                en("ui-layout-maximized"),
                en("ui-layout-column")
            ],
            "the order did not move"
        );
        assert!(page.use_button().is_none(), "the badge replaces the button");
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn reorder_and_remove_work_by_keyboard() {
    // xdotool moves a real X11 pointer and types into the focused X surface: no X session, no keys.
    if !crate::support::test_env::require_profile(
        "reorder_and_remove_work_by_keyboard",
        crate::support::DISPLAY_PROFILES,
    ) {
        return;
    }
    each_page(|page| {
        page.select(0);
        page.cards()[0].grab_focus();
        press_keys(&page.window, &["alt+Down"]);
        assert_eq!(
            page.card_titles(),
            [
                en("ui-layout-wide"),
                en("ui-layout-tall"),
                en("ui-layout-maximized"),
                en("ui-layout-column")
            ]
        );
        assert_eq!(
            page.emitted.borrow().last(),
            Some(&PreferencesChange::SetLayoutCycle(vec![
                LayoutId::Wide,
                LayoutId::Tall,
                LayoutId::Maximized,
                LayoutId::Column
            ]))
        );
        press_keys(&page.window, &["Delete"]);
        assert_eq!(
            page.card_titles(),
            [
                en("ui-layout-wide"),
                en("ui-layout-maximized"),
                en("ui-layout-column")
            ]
        );
        assert_eq!(
            page.emitted.borrow().last(),
            Some(&PreferencesChange::SetLayoutCycle(vec![
                LayoutId::Wide,
                LayoutId::Maximized,
                LayoutId::Column
            ]))
        );
    });
}

/// The limit rows stand together in the open group "When windows do not fit": nothing folds
/// them, so each row is on the page as it is.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn capacity_and_warning_live_together() {
    each_page(|page| {
        let title = en("ui-section-layouts-capacity");
        assert!(
            support::fold_toggle(&page.scope, &title).is_none(),
            "the capacity group is no fold"
        );
        for anchor in [
            ControlId::MinWidth.id(),
            ControlId::MinHeight.id(),
            ControlId::MaxCount.id(),
            ControlId::OverflowPolicy.id(),
            ControlId::OverflowHudWarning.id(),
        ] {
            assert!(
                support::find_present(&page.scope, anchor).is_some(),
                "{anchor} stands in the open capacity group"
            );
        }
    });
}

/// The limit rows explain themselves.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_limit_rows_and_the_folder_say_what_they_do() {
    each_page(|page| {
        support::open_folds(&page.scope);
        let labels = Page::labels(&page.scope);
        for id in [
            "ui-overflow-policy-help",
            "ui-overflow-hud-warning-help",
            "ui-layouts-folder-hint",
        ] {
            assert!(
                labels.iter().any(|label| label.text() == en(id)),
                "{id} is on the page"
            );
        }
    });
}

/// The row under a dragged row shows where it lands, the row of the layout in use too: its
/// drop edge paints over its flat look.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_row_in_use_draws_the_drop_line() {
    each_page(|page| {
        let row = page.cards()[page.cards_in_use()[0]].clone();
        let paint = || {
            use gtk4::gdk::prelude::PaintableExt;
            // The class change reaches the paint only through a frame: with a stalled frame
            // clock the paint is the one recorded before it, so a stall is named, not read as
            // a missing drop line.
            let ticks = || page.window.frame_clock().map(|clock| clock.frame_counter());
            let before = ticks();
            tessera_ui_linux_test_support::gtk::pump_frames(&page.window, 3);
            assert!(
                ticks() > before,
                "{}: the window's frame clock ticks",
                page.style
            );
            let (w, h) = (row.width(), row.height());
            let snapshot = gtk4::Snapshot::new();
            gtk4::WidgetPaintable::new(Some(&row)).snapshot(&snapshot, f64::from(w), f64::from(h));
            let texture = page.window.renderer().expect("a renderer").render_texture(
                snapshot.to_node().expect("the row paints"),
                Some(&gtk4::graphene::Rect::new(0.0, 0.0, w as f32, h as f32)),
            );
            let stride = texture.width() as usize * 4;
            let mut bytes = vec![0u8; stride * texture.height() as usize];
            texture.download(&mut bytes, stride);
            // The middle pixels of the last lines: the drop line lies over the bottom edge.
            let height = texture.height() as usize;
            (height - 6..height)
                .flat_map(|y| bytes[y * stride + stride / 2..][..4].to_vec())
                .collect::<Vec<u8>>()
        };
        let flat = paint();
        row.add_css_class("tessera-drop-below");
        settle();
        assert_ne!(paint(), flat, "{}: the drop line is drawn", page.style);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_cycle_draws_one_line_between_its_rows_and_none_around_them() {
    // `.cycle-row { border-top }`, `.cycle-row:first-child { border-top: 0 }`: the line the core
    // declares between two rows is the only one, one hairline thick.
    each_page(|page| {
        let cards = page.cards();
        let lines = support::lines_across(&cards);
        let mut expected = vec![vec![0]; lines.len()];
        expected[0].clear();
        assert_eq!(
            lines,
            expected,
            "{}: the lines of each row; list={:?}; rows={:?}",
            page.style,
            cards[0]
                .parent()
                .and_then(|list| list.compute_bounds(&list)),
            cards
                .iter()
                .map(|row| (row.height(), row.css_classes()))
                .collect::<Vec<_>>()
        );
    });
}

#[test]
#[ignore = "live session: needs GTK and libadwaita"]
#[allow(deprecated)] // GTK exposes computed border and padding through StyleContext.
fn the_cycle_has_one_border_and_keeps_its_inset() {
    let edges = |b: gtk4::Border| [b.top(), b.right(), b.bottom(), b.left()];
    each_page(move |page| {
        let list = page.cards()[0].parent().expect("cycle list");
        let scroller = list
            .ancestor(gtk4::ScrolledWindow::static_type())
            .expect("cycle scroller");
        assert!(scroller.has_css_class("tessera-boxed"));
        let outer = scroller.style_context();
        if page.style == "adwaita" {
            assert!(list.has_css_class("tessera-cycle-list"));
            let inner = edges(list.style_context().border());
            assert!(inner.iter().all(|width| *width > 0));
            assert_eq!(edges(outer.border()), [0; 4]);
            assert_eq!(edges(outer.padding()), inner);
        } else {
            assert!(edges(outer.border()).iter().all(|width| *width > 0));
        }
    });
}
