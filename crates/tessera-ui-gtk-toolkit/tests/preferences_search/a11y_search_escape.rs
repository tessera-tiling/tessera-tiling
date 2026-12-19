// SPDX-License-Identifier: GPL-3.0-or-later
//! Escape in the search field clears a typed query, and closes the window once the field is
//! empty (GNOME HIG; WCAG 2.1.1). GtkSearchEntry binds Escape to `stop-search` and nothing else,
//! so without a handler the key neither cleared the query nor reached the window's Escape
//! controller.
//!
//! The key goes through the X server like a keyboard's: X event, GDK, GTK key bindings.
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_search a11y_search_escape::`.

use crate::support;

use std::rc::Rc;

use crate::support::{find_typed, press_keys, settle, wait_until};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::present_preferences;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_in_the_search_field_clears_the_query_then_closes_the_window() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.a11y_search_escape");
        let model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("en"),
        );
        let window = present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
        window.present();
        settle();
        let search: gtk4::SearchEntry =
            find_typed(window.upcast_ref()).expect("the window has a search entry");
        search.grab_focus();
        search.set_text("window");
        assert!(wait_until(|| {
            gtk4::prelude::RootExt::focus(&window).is_some_and(|focus| {
                focus.is_ancestor(&search) || focus == *search.upcast_ref::<gtk4::Widget>()
            })
        }));

        press_keys(&window, &["Escape"]);
        settle();
        assert!(
            search.text().is_empty(),
            "Escape clears the typed query, text: {:?}",
            search.text()
        );
        assert!(
            window.is_visible(),
            "clearing the query keeps the window open"
        );

        press_keys(&window, &["Escape"]);
        settle();
        assert!(
            !window.is_visible(),
            "Escape in the empty field closes the window"
        );
        window.destroy();
    });
}
