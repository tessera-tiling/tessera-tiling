// SPDX-License-Identifier: GPL-3.0-or-later
//! Tier 3 backend port behavior suites (registry, driver, tracker, drag).

#[path = "backend_registry.rs"]
mod backend_registry;
#[path = "backend_tick.rs"]
mod backend_tick;
#[path = "conformance_kit.rs"]
mod conformance_kit;
#[path = "drag_state.rs"]
mod drag_state;
#[path = "driver.rs"]
mod driver;
#[path = "facet_forwarding.rs"]
mod facet_forwarding;
#[path = "frame_ledger_golden.rs"]
mod frame_ledger_golden;
#[path = "grab_policy.rs"]
mod grab_policy;
#[path = "native_facets.rs"]
mod native_facets;
#[path = "native_operations.rs"]
mod native_operations;
#[path = "parity_ledger.rs"]
mod parity_ledger;
#[path = "registry_permutations.rs"]
mod registry_permutations;
#[path = "tracker_state.rs"]
mod tracker_state;
