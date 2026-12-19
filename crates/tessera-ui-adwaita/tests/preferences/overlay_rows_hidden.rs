// SPDX-License-Identifier: GPL-3.0-or-later
//! In the libadwaita look the overlay options of the notification group exist only with the
//! overlay channel: the core page drops them with the system channel (`overlay_row_shown`), so
//! no widget is anchored for them, and with the overlay channel each is a visible row.
//!
//! Needs a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test overlay_rows_hidden`.

use crate::support;

use std::rc::Rc;

use crate::support::{adwaita_look, find_widget, settle, wait_until};
use gtk4::prelude::*;
use tessera_settings::{NotificationStyle, Settings};
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::present_preferences;

const HUD_ROWS: [&str; 3] = [
    "application.layout-hud",
    "application.layout-hud-space",
    "application.window-count-hud",
];

/// The control named `anchor`, or none when the page does not draw it.
fn drawn(root: &gtk4::Widget, anchor: &str) -> Option<gtk4::Widget> {
    find_widget(root, &|widget| widget.widget_name() == anchor)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn overlay_options_appear_only_with_the_overlay_channel_in_libadwaita() {
    if !support::libadwaita_or_unrun(
        "overlay_options_appear_only_with_the_overlay_channel_in_libadwaita",
    ) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let localizer = crate::support::en_localizer();
        for (style, expected) in [
            (NotificationStyle::System, false),
            (NotificationStyle::Hud, true),
        ] {
            let app =
                support::application(format!("app.tesseratiling.test.adwOverlayRows{expected}"));
            let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
            model.active_tab = tessera_ui::SectionId::Application;
            model.general.notification_style = style;
            let window =
                present_preferences(&app, adwaita_look().as_ref(), &model, Rc::new(|_| {}));
            window.present();
            assert!(wait_until(|| window.is_active()));
            settle();
            let root: gtk4::Widget = window.clone().upcast();
            for anchor in HUD_ROWS {
                let row = drawn(&root, anchor);
                if expected {
                    let row = row.unwrap_or_else(|| panic!("no control is anchored at {anchor}"));
                    assert!(row.is_visible(), "{anchor} with {style:?} is not visible");
                } else {
                    assert!(row.is_none(), "{anchor} with {style:?} is still drawn");
                }
            }
            window.destroy();
        }
    });
}
