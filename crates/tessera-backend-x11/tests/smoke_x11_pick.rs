// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Tier 4: the pick suites against a real X display. They stay out of `smoke_x11` because the pick
//! needs the pointer and the stacking order to itself: windows another suite leaves behind in the
//! same process change what a click resolves to.

mod common;

#[path = "smoke_x11/live_pick.rs"]
mod live_pick;
#[path = "smoke_x11/live_pick_keyboard.rs"]
mod live_pick_keyboard;
