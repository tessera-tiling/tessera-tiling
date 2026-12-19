// SPDX-License-Identifier: GPL-3.0-or-later
//! Every action the provider registers to show the preferences window reports a window that
//! cannot open once, with the open message, through `take_failures`.
//!
//! The actions run on a spawned thread: AppKit refuses a window anywhere but the process main
//! thread, so no window is shown and no Accessibility permission is needed.
#![cfg(target_os = "macos")]

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
use tessera_ui_macos::AppKitRuntimeAdapter;

#[path = "../common/mod.rs"]
mod common;

const OPEN_FAILED: tessera_i18n::Message = tessera_i18n::ids::ERROR_UI_MACOS_PREFERENCES_OPEN;

#[test]
fn every_action_that_opens_the_window_reports_a_failed_open_once() {
    std::thread::spawn(|| {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let model = PreferencesModel::new(&Localizer::with_locale("en"));
        let shown = model.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || shown.clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_| Ok(())),
        );

        let mut actions = vec![
            tessera_ui::PREFERENCES_ACTION.to_owned(),
            tessera_ui::PERMISSIONS_ACTION.to_owned(),
            tessera_ui::RESET_LAYOUTS_ACTION.to_owned(),
        ];
        actions.extend(
            SectionId::all()
                .iter()
                .copied()
                .map(preferences_page_action),
        );

        for action in actions {
            assert!(adapter.has_action(&action), "{action} is registered");
            adapter.activate_action(&action);

            let failures = adapter.take_failures();
            assert_eq!(failures.len(), 1, "{action}: {failures:?}");
            assert_eq!(failures[0].message_id, OPEN_FAILED, "{action}");
        }
    })
    .join()
    .expect("the actions ran without a panic");
}
