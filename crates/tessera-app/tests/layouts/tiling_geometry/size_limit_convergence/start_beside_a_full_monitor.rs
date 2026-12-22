// SPDX-License-Identifier: GPL-3.0-or-later
//! A monitor whose windows do not fit at the start changes nothing for the other monitors, and
//! the user is told once.

use super::*;

use std::sync::Arc;

use tessera_app::wiring::App;

/// Windows 1 and 2 side by side on A, 1000 px wide, and 3 to 7 one above the other on B.
fn load(settings: &str) -> Fixture {
    let mut inventory = snapshot();
    inventory.windows = (1..=7)
        .map(|id| match id {
            1 | 2 => window(id, SCREEN_A, rect(10, 10, 640, 600)),
            _ => window(id, SCREEN_B, rect(1010, 10, 640, 600)),
        })
        .collect();
    let config = format!(
        "layouts: [column, row]\nindependent-layouts-per-output: true\n\
         tessera-output-layouts: {{ A: column, B: row }}\n{settings}"
    );
    fixture_with(&config, Some(inventory))
}

fn start(settings: &str) -> Fixture {
    let mut fx = load(settings);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    fx
}

/// The windows that a restarted session asks to minimize while it loads.
fn minimized_at_the_restart(settings: &str) -> Vec<String> {
    let fx = load(settings);
    // `BackendRegistry` holds `'static` factories; the common fixtures leak one tiny fake the same way.
    let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&fx.shared))));
    let registry = tessera_backend::BackendRegistry::new().register(factory);
    App::load_with_registry(fx.config.clone(), "en", &registry).unwrap();
    let mut log = fx.shared.take();
    log.retain(|line| line.starts_with("minimize:"));
    log.sort();
    log
}

const FULL: &str = "window-minimum-width: 600\n";

#[test]
fn the_window_limit_holds_beside_a_monitor_that_is_full_at_the_start() {
    let limit = "window-max-count: 3\n";
    let expected = minimized_at_the_restart(limit);
    assert_eq!(expected.len(), 2, "the setup");
    assert_eq!(
        minimized_at_the_restart(&format!("{limit}{FULL}")),
        expected
    );
}

#[test]
fn a_full_monitor_at_the_start_is_told_once_and_only_while_tiling_is_on() {
    let notice = "The minimum window size in the preferences does not fit monitor A";
    assert_eq!(start(FULL).take_feedback(), [notice]);
    let mut off = start(&format!("{FULL}tiling-enabled: false\n"));
    assert_eq!(off.take_feedback(), Vec::<String>::new());
}
