// SPDX-License-Identifier: GPL-3.0-or-later
//! The pick events a session reports, shared by the fake-compositor and live picker tests.

use std::time::{Duration, Instant};

use tessera_backend::SessionDriver;
use tessera_backend::registry::BackendEvent;

/// The pick events the driver reports until one shows or `patience` runs out, and once more
/// after, so a duplicate would show.
pub fn picks(driver: &dyn SessionDriver, patience: Duration) -> Vec<BackendEvent> {
    let mut found = Vec::new();
    let deadline = Instant::now() + patience;
    let drain = |found: &mut Vec<BackendEvent>| {
        found.extend(
            driver
                .events()
                .expect("events")
                .into_iter()
                .filter(|event| {
                    matches!(
                        event,
                        BackendEvent::WindowPicked { .. } | BackendEvent::PickCancelled
                    )
                }),
        );
    };
    while found.is_empty() && Instant::now() < deadline {
        drain(&mut found);
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(150));
    drain(&mut found);
    found
}
