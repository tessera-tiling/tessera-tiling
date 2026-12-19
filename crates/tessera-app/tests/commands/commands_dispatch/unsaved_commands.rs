// SPDX-License-Identifier: GPL-3.0-or-later
//! The commands whose footprint owes no write: a restart reads the same file
//! and the same layouts, because the configuration has no key for them.

use tessera_config::load_config;
use tessera_core::LayoutMemory;

use super::*;

fn assert_nothing_is_saved(command: Command) {
    let mut fx = fixture(CONFIG);
    let before = std::fs::read_to_string(&fx.config).unwrap();
    let layouts_before = load_config(&fx.config).unwrap().0.workspace_layouts();

    fx.handle(tessera_app::wiring::Input::Command(command.clone()))
        .map(drop)
        .unwrap();
    fx.write_scheduled_save();

    assert_eq!(
        std::fs::read_to_string(&fx.config).unwrap(),
        before,
        "{command:?} must not rewrite the configuration"
    );
    assert_eq!(
        load_config(&fx.config).unwrap().0.workspace_layouts(),
        layouts_before,
        "{command:?} must not change the saved layouts"
    );
}

#[test]
fn selecting_the_layout_memory_writes_nothing() {
    assert_nothing_is_saved(Command::SetLayoutMemory(LayoutMemory::Global));
}

#[test]
fn selecting_the_arrangement_writes_nothing() {
    assert_nothing_is_saved(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    ));
}

#[test]
fn selecting_the_scope_writes_nothing() {
    assert_nothing_is_saved(Command::SelectScope(TilingScope::AllOutputs));
}
