// SPDX-License-Identifier: GPL-3.0-or-later
//! A body run once per compiled look.

use std::rc::Rc;

use tessera_ui_gtk_toolkit::preferences::GtkLook;

use super::looks;

/// Runs `body` once per compiled look (plain GTK and, when it loads, libadwaita) on the
/// `test_synced` thread. `TESSERA_REQUIRE_ADWAITA` turns a missing libadwaita look into a failure.
pub fn each_look(
    body: impl Fn(&str, &Rc<dyn GtkLook>)
    + Send
    + std::panic::UnwindSafe
    + std::panic::RefUnwindSafe
    + 'static,
) {
    super::synced(move || {
        gtk4::init().expect("GTK display is available");
        let looks = looks();
        assert!(
            looks.iter().any(|(style, _)| *style == "adwaita")
                || std::env::var_os("TESSERA_REQUIRE_ADWAITA").is_none(),
            "TESSERA_REQUIRE_ADWAITA is set but the libadwaita look is missing"
        );
        for (style, look) in looks {
            if style == "adwaita"
                && let Some(adw_look) = tessera_ui_linux_test_support::adwaita::widget_suite_look()
            {
                let _ = adw_look.adw().init();
            }
            body(style, &look);
        }
    });
}
