// SPDX-License-Identifier: Elastic-2.0
//! The Pro licence and its seats, configuration sync, and the features they gate.

mod control_sync;
mod custom_layout_suspension;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod lease_end;
mod license;
mod license_file;
mod presets;
mod profiles_page;
mod require;
mod seat_fakes;
mod session;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod store_restart;
mod sync_cli;
mod sync_folder_contract;
mod sync_pro_gate;
mod v2_upgrade;
mod wiring_license;
mod wiring_seat;
mod wiring_sync;
