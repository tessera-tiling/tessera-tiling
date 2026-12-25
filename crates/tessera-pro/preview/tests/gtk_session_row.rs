// SPDX-License-Identifier: Elastic-2.0
#![cfg(target_os = "linux")]
//! The Window sessions page with the longest row a session can have, in both GTK looks.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_pro::preferences::window_sessions;
use tessera_pro::preferences::window_sessions_pane::{WindowSessionRow, WindowSessionsPaneModel};
use tessera_ui::extension::set_page_state;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook, show_section};
use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_ui_linux_test_support::gtk::{
    OpenPreferences, is_shown, settle, synced, widgets_under,
};

const NAME: &str = "Quarterly planning with the finance team";

/// Whether the reader presses or types in `widget`.
fn is_control(widget: &gtk4::Widget) -> bool {
    widget.is::<gtk4::Button>() || widget.is::<gtk4::Switch>() || widget.is::<gtk4::Entry>()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_control_beside_the_longest_session_is_inside_the_window() {
    synced(|| {
        gtk4::init().expect("GTK display is available");
        if !libadwaita_or_unrun("every_control_beside_the_longest_session_is_inside_the_window") {
            return;
        }
        let looks: [(&str, Rc<dyn GtkLook>); 2] =
            [("gtk", Rc::new(PlainLook)), ("adwaita", adwaita_look())];
        let mut outside = Vec::new();
        let narrow = i32::try_from(WindowSpec::PREFERENCES.narrow_width()).expect("narrow width");
        for (style, look) in looks {
            for locale in ["en", "de", "ru"] {
                for width in [1120, 430, narrow] {
                    let preview = tessera_pro_preview::for_capture_page("window-sessions");
                    let reference = preview.reference;
                    let open = OpenPreferences::builder(Rc::clone(&look))
                        .id(&format!("session-row.{style}.{locale}.{width}"))
                        .locale(locale)
                        .sections(preview.sections)
                        .model(reference)
                        .model(|model| {
                            let state = WindowSessionsPaneModel {
                                sessions: vec![WindowSessionRow {
                                    name: NAME.to_owned(),
                                    entries: 12,
                                    saved_at: "12/12 09:14".to_owned(),
                                }],
                                shortcuts: [(
                                    NAME.to_owned(),
                                    "<Super><Control><Alt><Shift>F12".to_owned(),
                                )]
                                .into(),
                                refused: vec![NAME.to_owned()],
                                ..WindowSessionsPaneModel::default()
                            };
                            set_page_state(model, window_sessions::SECTION, &state);
                        })
                        .size(width, 900)
                        .open();
                    assert!(show_section(&open.window, window_sessions::SECTION));
                    settle();
                    let room = f64::from(width);
                    for control in widgets_under(open.window.upcast_ref()) {
                        if !is_control(&control) || !is_shown(&control) {
                            continue;
                        }
                        let place = control.compute_bounds(&open.window).expect("a place");
                        let end = f64::from(place.x() + place.width());
                        if f64::from(place.x()) < 0.0 || end > room {
                            outside.push(format!(
                                "{style} {locale} {width}: {:?} ends at {end}",
                                control.widget_name()
                            ));
                        }
                    }
                }
            }
        }
        assert!(outside.is_empty(), "{}", outside.join("\n"));
    });
}
