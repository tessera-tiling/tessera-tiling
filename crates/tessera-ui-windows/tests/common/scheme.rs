// SPDX-License-Identifier: GPL-3.0-or-later
//! The light and the dark scheme of an open window, seen in its pixels.

use std::time::Duration;

use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::plugin::{notify_accent, notify_scheme};
use windows::Win32::Foundation::HWND;

use super::uia::{Printed, pump_for, wait_until};

/// Gives the scheme and the accent back to the system when the test ends.
pub struct SystemColors;

impl Drop for SystemColors {
    fn drop(&mut self) {
        notify_accent(None);
        notify_scheme(SchemeChoice::System);
    }
}

/// Paints `window` in the dark or the light scheme and returns once its lower edge has it.
pub fn show_scheme(window: HWND, dark: bool) {
    notify_scheme(if dark {
        SchemeChoice::Dark
    } else {
        SchemeChoice::Light
    });
    wait_until(Duration::from_secs(20), || {
        let shot = Printed::of(window);
        let middle = (shot.bounds.left + shot.bounds.right) / 2;
        let ground = shot.at(middle, shot.bounds.bottom - 24);
        ((ground.iter().sum::<i32>() < 3 * 128) == dark).then_some(())
    })
    .unwrap_or_else(|| panic!("the window does not take the scheme, dark {dark}"));
    // The controls cross-fade to the new colours; no event says that they are done.
    pump_for(Duration::from_millis(500));
}
