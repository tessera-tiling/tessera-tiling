// SPDX-License-Identifier: GPL-3.0-or-later
//! A layout the session cannot remember because the file holds a malformed
//! value is reported, never mistaken for "nothing changed": the preferences
//! refuse the change and the automatic persistence logs it once. That the
//! user's value stays in the file is the configuration's rule
//! (`tessera-config`, `tests/persistence/malformed_layout.rs`).
#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use std::sync::Arc;

use tessera_app::message_ids;
use tessera_app::wiring::App;
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;
use tessera_core::model::ArrangementMode;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesChange;

const WORKSPACE_FILE: &str =
    "per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\ntessera-workspace-layouts: wide\n";
const OUTPUT_FILE: &str = "layouts:\n  - tall\n  - wide\ntessera-output-layouts: column\n";

/// What the calling thread's session logged at `warn` or above while `run` ran.
///
/// The shared capture reads the log of the thread that runs, and keeps the
/// global subscriber the session installs: a second one cannot be installed.
fn logged(run: impl FnOnce()) -> String {
    capture_logs("warn", run).1
}

fn reports(printed: &str) -> usize {
    printed
        .matches(message_ids::LAYOUT_MALFORMED.as_str())
        .count()
}

#[test]
fn a_layout_the_file_cannot_hold_reaches_the_user_as_a_localized_partial_failure() {
    // The detail is rendered when the change fails, in the session's locale.
    for locale in ["en", "pt-BR"] {
        let fx = fixture(WORKSPACE_FILE);
        let before = std::fs::read_to_string(&fx.config).unwrap();
        // `BackendRegistry` holds `'static` factories; the common fixtures leak one tiny fake the same way.
        let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&fx.shared))));
        let registry = tessera_backend::BackendRegistry::new().register(factory);
        let (mut session, _) =
            App::load_with_registry(fx.config.clone(), locale, &registry).unwrap();

        // Wide differs from the layout in force, so the change retiles (effects
        // run) before the file refuses it: the failure is partial, not a clean refusal.
        let error = apply_change(
            &mut session,
            PreferencesChange::SetWorkspaceLayout {
                workspace: 0,
                layout: LayoutId::Wide,
            },
        )
        .expect_err("the file cannot hold the layout, so the change is not reported as applied");

        assert_eq!(error.message_id(), message_ids::PREFERENCES_PARTIAL);
        let localizer = Localizer::with_locale(locale);
        let rendered = error.render(&localizer);
        let partial = localizer.text(message_ids::PREFERENCES_PARTIAL);
        let detail = localizer.text(message_ids::LAYOUT_MALFORMED);
        assert!(rendered.starts_with(&partial), "{locale}: {rendered}");
        assert!(rendered.contains(&detail), "{locale}: {rendered}");
        assert!(
            rendered.contains("tessera-workspace-layouts"),
            "{locale}: {rendered}"
        );
        assert_eq!(std::fs::read_to_string(&fx.config).unwrap(), before);
    }
}

#[test]
fn a_malformed_workspace_layouts_value_is_logged_once_across_layout_changes() {
    let mut fx = fixture(WORKSPACE_FILE);
    let printed = logged(|| {
        for layout in [LayoutId::Wide, LayoutId::Tall, LayoutId::Wide] {
            fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
                layout,
            )))
            .map(drop)
            .unwrap();
        }
    });

    assert_eq!(reports(&printed), 1, "{printed}");
}

#[test]
fn a_malformed_output_layouts_value_is_logged_once_across_layout_changes() {
    let mut fx = fixture(OUTPUT_FILE);
    // Selecting the arrangement already persists the per-output layouts, so it
    // is where the malformed value is first reported.
    let printed = logged(|| {
        fx.handle(tessera_app::wiring::Input::Command(
            Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        ))
        .map(drop)
        .unwrap();
        for layout in [LayoutId::Wide, LayoutId::Tall, LayoutId::Wide] {
            fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
                layout,
            )))
            .map(drop)
            .unwrap();
        }
    });

    assert_eq!(reports(&printed), 1, "{printed}");
}
