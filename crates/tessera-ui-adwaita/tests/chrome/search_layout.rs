// SPDX-License-Identifier: GPL-3.0-or-later
//! Search popovers must allocate their rows after wrapping, not clip their text.

use crate::support;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_empty_search_paragraph_gets_its_full_wrapped_height() {
    if !support::require_adwaita_display("the_empty_search_paragraph_gets_its_full_wrapped_height")
    {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("private GTK display");
        let app = support::application("app.tesseratiling.SearchAllocation");
        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("pt-BR"));
        let window = support::open_preferences(&app, support::adwaita_look())
            .model(model)
            .open();
        let root = window.upcast_ref::<gtk4::Widget>();
        let search = support::find_widget(root, &|w| w.widget_name() == "navigation-search")
            .and_downcast::<gtk4::SearchEntry>()
            .expect("navigation search");
        assert!(
            support::wait_until(|| search.width() > 0),
            "field is laid out"
        );
        search.set_text("layout");
        let results = support::search_results_list(root).expect("search results");
        assert!(support::wait_until(|| results.row_at_index(0).is_some()));
        assert!(support::wait_until(|| results.row_at_index(7).is_some()));
        assert!(results.row_at_index(8).is_none(), "eight search results");
        support::settle_for(40, std::time::Duration::from_millis(10));
        let scroller = results
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("native search scroller");
        for index in 0..8 {
            let row = results.row_at_index(index).expect("search result");
            let bounds = row.compute_bounds(&scroller).expect("result bounds");
            assert!(
                bounds.y() >= 0.0 && bounds.y() + bounds.height() <= scroller.height() as f32 + 1.0,
                "result {index} clipped: {bounds:?}, viewport height {}",
                scroller.height()
            );
        }
        search.set_text("zzzz");
        assert!(support::wait_until(|| {
            results.row_at_index(1).is_none()
                && support::find_widget(results.upcast_ref(), &|w| w.is::<gtk4::Label>()).is_some()
        }));
        let paragraph = support::find_widget(results.upcast_ref(), &|w| w.is::<gtk4::Label>())
            .and_downcast::<gtk4::Label>()
            .expect("empty-state paragraph");
        let allocated = support::wait_until(|| paragraph.width() > 0 && paragraph.height() > 0);
        assert!(
            allocated,
            "paragraph is allocated: {}x{} mapped={} text={:?}",
            paragraph.width(),
            paragraph.height(),
            paragraph.is_mapped(),
            paragraph.text()
        );
        support::settle_for(40, std::time::Duration::from_millis(10));
        // `width()`/`height()` are the allocation without the margins; `measure` includes them.
        let outer_width = paragraph.width() + paragraph.margin_start() + paragraph.margin_end();
        let (_, natural, _, _) = paragraph.measure(gtk4::Orientation::Vertical, outer_width);
        let needed = natural - paragraph.margin_top() - paragraph.margin_bottom();
        assert!(
            paragraph.height() >= needed,
            "wrapped paragraph allocated {} px, needs {needed} px at width {}",
            paragraph.height(),
            paragraph.width(),
        );
        window.destroy();
    });
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_sidebar_search_matches_reference_height() {
    if !support::require_adwaita_display("the_sidebar_search_matches_reference_height") {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("private GTK display");
        let app = support::application("app.tesseratiling.SearchHeight");
        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("pt-BR"));
        let window = support::open_preferences(&app, support::adwaita_look())
            .model(model)
            .open();
        let search = support::find_widget(window.upcast_ref(), &|widget| {
            widget.widget_name() == "navigation-search"
        })
        .and_downcast::<gtk4::SearchEntry>()
        .expect("navigation search");
        assert!(support::wait_until(|| search.height() > 0));
        assert_eq!(search.height(), 34, "reference search height");
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn search_clear_owns_the_shortcut_slot() {
    if !support::require_adwaita_display("search_clear_owns_the_shortcut_slot") {
        return;
    }
    support::synced(|| {
        gtk4::init().expect("private GTK display");
        let app = support::application("app.tesseratiling.SearchSlot");
        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        let window = support::open_preferences(&app, support::adwaita_look())
            .model(model)
            .open();
        let search = support::find_widget(window.upcast_ref(), &|w| {
            w.widget_name() == "navigation-search"
        })
        .and_downcast::<gtk4::SearchEntry>()
        .expect("navigation search");
        let overlay = search.parent().expect("search overlay");
        let cap = support::find_widget(&overlay, &|w| w.has_css_class("tessera-kbd"))
            .expect("shortcut cap");
        assert!(support::wait_until(|| cap.is_mapped() && cap.width() > 0));
        let clear_icon = || {
            support::find_widget(search.upcast_ref(), &|w| {
                w.is_mapped()
                    && w.width() > 0
                    && w.downcast_ref::<gtk4::Image>()
                        .and_then(gtk4::Image::icon_name)
                        .is_some_and(|name| name.contains("clear"))
            })
        };
        for query in ["layout", " "] {
            search.set_text(query);
            assert!(support::wait_until(|| clear_icon().is_some()));
            let clear = clear_icon()
                .expect("mapped clear icon")
                .compute_bounds(&overlay)
                .expect("clear bounds");
            if cap.is_mapped() {
                let bounds = cap.compute_bounds(&overlay).expect("shortcut bounds");
                assert!(
                    bounds.intersection(&clear).is_none(),
                    "shortcut {bounds:?} overlaps clear {clear:?}"
                );
            }
            assert!(!cap.is_mapped());
            search.set_text("");
            assert!(support::wait_until(
                || cap.is_mapped() && clear_icon().is_none()
            ));
        }
        window.destroy();
    });
}
