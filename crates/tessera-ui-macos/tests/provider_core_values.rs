// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]

#[path = "common/mod.rs"]
mod common;
#[path = "provider/core_values.rs"]
mod core_values;
#[path = "common/guide_picture.rs"]
mod guide_picture;
#[path = "hud/mac_hud.rs"]
mod mac_hud;

fn main() {
    core_values::check_reported_permission_accent();
    core_values::run();
}
