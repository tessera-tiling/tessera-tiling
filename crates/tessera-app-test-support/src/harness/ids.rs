// SPDX-License-Identifier: GPL-3.0-or-later
//! The identities the tests name: the fake outputs, and the core id behind an output name.

use tessera_app::wiring::App;
use tessera_backend::OutputId;

pub const SCREEN_A: OutputId = OutputId::new(1);
pub const SCREEN_B: OutputId = OutputId::new(2);

/// The core id of the output the fake backend names `name`.
pub fn output_id(session: &App, name: &str) -> tessera_core::OutputId {
    session
        .output_names()
        .into_iter()
        .find_map(|(id, label)| (label == name).then_some(id))
        .unwrap_or_else(|| panic!("output {name} is connected"))
}

/// The workspace a window is on once its pending move is counted: the one it
/// was sent to until the backend confirms or the request is given up.
pub fn effective_workspace(
    session: &tessera_core::Session,
    window: tessera_backend::WindowId,
) -> u32 {
    let window = session.window(window).expect("the window is managed");
    session
        .effective_membership(window)
        .workspace_or(session.workspace)
        .raw()
}
