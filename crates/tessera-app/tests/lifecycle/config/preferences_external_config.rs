// SPDX-License-Identifier: GPL-3.0-or-later
//! External configuration updates are visible when preferences are opened again.

use tessera_app::wiring::{Input, preferences_model};

#[allow(unused_imports)]
use crate::config::common;

#[test]
fn reopening_preferences_after_external_config_change_reads_new_values() {
    let mut fx = common::fixture(
        "layouts:\n  - tall\n  - wide\nwindow-margins: true\nwindow-margin-size: 8\nscreen-padding-top: 6\n",
    );

    let first_open = preferences_model(&fx.session);
    assert_eq!(first_open.general.window_margin_size, 8);
    assert_eq!(first_open.general.screen_padding.top, 6);

    std::fs::write(
        &fx.config,
        "layouts:\n  - tall\n  - wide\nwindow-margins: true\nwindow-margin-size: 0\nscreen-padding-top: 19\n",
    )
    .unwrap();
    fx.session
        .handle(Input::Reload)
        .result
        .expect("external configuration should reload");

    let reopened = preferences_model(&fx.session);
    assert_eq!(reopened.general.window_margin_size, 0);
    assert_eq!(reopened.general.screen_padding.top, 19);
}
