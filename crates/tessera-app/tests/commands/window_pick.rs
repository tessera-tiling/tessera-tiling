// SPDX-License-Identifier: GPL-3.0-or-later
//! The pick by click of the rule editors, as the session
//! sees it: a state machine `Idle → Picking → Picked | Cancelled` that only
//! starts through the backend's picker facet and only moves on the backend's
//! events.

use tessera_app_test_support::harness as common;
mod fake;
mod picker_editors;
mod session;

fn mousepad_row(
    app_name: Option<&str>,
    size: Option<(u32, u32)>,
    title: Option<&str>,
) -> tessera_ui::preferences::OpenWindowRow {
    tessera_ui::preferences::OpenWindowRow {
        app_name: app_name.map(str::to_owned),
        size,
        app: "Mousepad".into(),
        instance: "mousepad".into(),
        identity: tessera_core::ApplicationIdentity {
            reported_class: Some("Mousepad".into()),
            ..tessera_core::ApplicationIdentity::from_wm_class("Mousepad")
        },
        title: title.map(str::to_owned),
        placement: None,
        workspace: None,
    }
}
