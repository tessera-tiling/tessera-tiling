// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared rows-actions table (`tessera_ui_test_support::conformance`) through the real
//! application layer: every change of every row is accepted and, where the
//! table says so, saved in the file and read back from it; the changes the
//! table says must be refused leave the configuration and the file untouched.

#[allow(unused_imports)]
use crate::ui_and_parity::common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use common::{Input, Silent, fixture};
use tessera_app::wiring::preferences_on_change;
use tessera_settings::NotificationStyle;
use tessera_ui::notification::Notifier;
use tessera_ui_test_support::conformance::{RowOutcome, preference_rows_dispatch};

// Three area rules: the order row of the table moves the first one. The area
// memory (`per-workspace-layouts`) is on by default, so the main pane rows are
// saved with the area; with it off they stay out of the file
// (main_pane_preferences_persistence).
const SEED: &str = "layouts:\n  - tall\n  - wide\nworkspace-assignments:\n  - id: a\n    workspace: 0\n  - id: b\n    workspace: 1\n  - id: c\n    workspace: 2\n";

#[test]
fn every_row_of_the_shared_table_dispatches_and_round_trips() {
    preference_rows_dispatch(&mut |change| {
        let mut fx = fixture(SEED);
        let before = fx.session.config().clone();
        // The area entries are written by the debounced save, as in a session.
        let clock = fx.manual_clock();
        let session = Rc::new(RefCell::new(fx.session));
        let on_change = preferences_on_change(
            Rc::clone(&session),
            Rc::default(),
            Rc::new(RefCell::new(Notifier::with_strategies(
                NotificationStyle::Hud,
                Rc::new(Silent),
                Rc::new(Silent),
            ))),
            Rc::new(Cell::new("en")),
            tessera_i18n::LocaleEnv::default(),
        );
        let result = on_change(change);
        clock.advance(Duration::from_secs(1));
        session.borrow_mut().handle(Input::Tick).result.unwrap();
        let session_config = session.borrow().config().clone();
        // Extension values keep the numeric type they were built with in
        // memory (`Integer`) and come back as `Unsigned`; one pass through a
        // file makes the session's copy comparable with the saved one.
        let probe = fx.config.with_file_name("normalized.yml");
        tessera_config::save_config(&probe, &session_config).unwrap();
        let (after, _) = tessera_config::load_config(&probe).unwrap();
        let (reloaded, _) = tessera_config::load_config(&fx.config).unwrap();
        RowOutcome {
            result,
            before,
            after,
            reloaded,
        }
    });
}
