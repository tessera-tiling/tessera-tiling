// SPDX-License-Identifier: GPL-3.0-or-later
//! The main pane set in the Preferences is saved with the area while the area
//! memory is on, as the same change made by a shortcut is. How the file stores
//! and reads it back is the configuration's rule (`tessera-config`,
//! `tests/persistence/main_pane.rs`).
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use tessera_config::load_config;
use tessera_ui::PreferencesChange;

fn set_main_pane(fx: &mut Fixture) {
    apply_change(&mut fx.session, PreferencesChange::SetMainPaneRatio(70)).unwrap();
    apply_change(&mut fx.session, PreferencesChange::SetMainPaneCount(2)).unwrap();
    fx.write_scheduled_save();
}

#[test]
fn the_main_pane_set_in_the_preferences_is_saved_with_the_area() {
    let mut fx = fixture("per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\n");
    set_main_pane(&mut fx);

    let (saved, _) = load_config(&fx.config).unwrap();
    let entry = &saved.workspace_layout_entries()[&0];
    assert_eq!(entry.main_pane_ratio, Some(0.7));
    assert_eq!(entry.main_pane_count, Some(2));
}

#[test]
fn without_the_area_memory_the_main_pane_is_saved_outside_the_areas() {
    let mut fx = fixture("per-workspace-layouts: false\nlayouts:\n  - tall\n  - wide\n");
    set_main_pane(&mut fx);

    let (saved, _) = load_config(&fx.config).unwrap();
    assert!(saved.workspace_layout_entries().is_empty());
    let entry = saved.every_output_entry().expect("the shared main pane");
    assert_eq!(entry.main_pane_ratio, Some(0.7));
    assert_eq!(entry.main_pane_count, Some(2));
}

#[test]
fn the_main_pane_set_in_the_preferences_retiles_like_the_shortcut() {
    let screen = rect(0, 0, 1000, 800);
    let run = |change: &dyn Fn(&mut tessera_app::wiring::App)| {
        let mut inventory = snapshot();
        inventory.screen = screen;
        inventory.outputs.truncate(1);
        inventory.outputs[0].frame = Some(screen);
        inventory.windows = (1..=3)
            .map(|id| window(id, SCREEN_A, rect(10, 10, 600, 600)))
            .collect();
        let fx = fixture_with(
            "layouts:\n  - tall\nfloat-small-windows: false\n",
            Some(inventory),
        );
        *fx.shared.apply_frames.lock().unwrap() = true;
        let mut session = reopen(&fx.config, &fx.shared);
        let before = count(&fx.shared.log.lock().unwrap(), "geometry:");
        change(&mut session);
        let requests = count(&fx.shared.log.lock().unwrap(), "geometry:") - before;
        let frames: Vec<_> = (1..=3)
            .map(|id| {
                fx.shared
                    .inventory
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|inventory| {
                        inventory
                            .window(tessera_backend::WindowId::new(id))
                            .map(|info| info.frame)
                    })
            })
            .collect();
        (requests, frames)
    };

    let (shortcut_requests, shortcut_frames) = run(&|session| {
        session
            .handle(tessera_app::wiring::Input::Command(
                tessera_core::Command::SetMainPaneRatio(0.7),
            ))
            .result
            .map(drop)
            .unwrap();
    });
    let (preferences_requests, preferences_frames) = run(&|session| {
        apply_change(session, PreferencesChange::SetMainPaneRatio(70)).unwrap();
    });

    assert!(shortcut_requests > 0, "the shortcut must move windows");
    assert_eq!(preferences_requests, shortcut_requests);
    assert_eq!(preferences_frames, shortcut_frames);
}
