// SPDX-License-Identifier: GPL-3.0-or-later
//! Hermetic Windows adapter behavior suites over `FakeWin32Client` (any host).

#[path = "eligibility.rs"]
mod eligibility;
#[path = "events.rs"]
mod events;
#[path = "factory.rs"]
mod factory;
#[path = "output_physical_size.rs"]
mod output_physical_size;
#[path = "session_capabilities.rs"]
mod session_capabilities;
#[path = "session_events.rs"]
mod session_events;
#[path = "session_inspection.rs"]
mod session_inspection;
#[path = "session_pointer.rs"]
mod session_pointer;
