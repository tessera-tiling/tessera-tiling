// SPDX-License-Identifier: GPL-3.0-or-later
//! Tier 3 configuration behavior suites (bindings, persistence, preferences, projection, schema,
//! licence file, window rules, and workspaces).

mod support;

#[path = "bindings/main.rs"]
mod bindings;
mod first_frames;
#[path = "persistence/main.rs"]
mod persistence;
#[path = "preferences/main.rs"]
mod preferences;
#[path = "projection/main.rs"]
mod projection;
#[path = "schema/main.rs"]
mod schema;
#[path = "sync_projection/main.rs"]
mod sync_projection;
#[path = "windows_rules/main.rs"]
mod windows_rules;
#[path = "workspaces/main.rs"]
mod workspaces;
