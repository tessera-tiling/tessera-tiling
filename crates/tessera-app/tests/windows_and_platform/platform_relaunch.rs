// SPDX-License-Identifier: GPL-3.0-or-later
//! The relaunch mechanism lives in the platform seam; the wiring only decides when.

use std::path::Path;

#[test]
fn a_relaunch_that_cannot_start_is_a_localized_error() {
    let missing = Path::new("/nonexistent/tessera-relaunch-target");
    let error = tessera_app::platform::relaunch(missing).unwrap_err();
    assert_eq!(
        error.message_id(),
        tessera_i18n::ids::ERROR_APP_RELAUNCH_EXEC
    );
}
