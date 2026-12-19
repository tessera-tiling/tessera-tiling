// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless window/app/environment inspection behind `tessera debug...`.
//!
//! The policy functions are pure and always run. The live test runs under
//! `common::live_or_unrun`: without the test environment it reports itself as
//! not run.

use tessera_backend::{FrameExtents, REDACTED_TITLE};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_x11::xfwm4::debug::{
    inspect_apps_with_rules, inspect_environment, inspect_windows_with_rules,
};
use tessera_core::rules::WindowRuleSet;

use crate::common;

/// Waits up to the shared live deadline for `predicate`.
fn wait_for(predicate: impl FnMut() -> bool) -> bool {
    common::wait_for(common::DEADLINE, predicate)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_inspection_is_consistent_when_an_x_server_is_reachable() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    use x11rb::connection::Connection as _;
    let (connection, screen) = common::connect();
    let root = connection.setup().roots[screen].root;

    let rules = WindowRuleSet::default();
    let managed = inspect_windows_with_rules(&connection, root, false, false, &rules)
        .expect("managed windows");
    let everything =
        inspect_windows_with_rules(&connection, root, true, true, &rules).expect("all windows");
    assert!(managed.iter().all(|window| window.is_managed));
    assert!(everything.len() >= managed.len());
    assert!(
        everything
            .iter()
            .all(|window| window.title == REDACTED_TITLE)
    );
    for window in &managed {
        assert!(
            everything.iter().any(|other| other.id == window.id),
            "managed window {:#x} must also appear in the full list",
            window.id
        );
    }

    let apps = inspect_apps_with_rules(&connection, root, true, &rules).expect("apps");
    let total_app_windows: usize = apps.iter().map(|app| app.window_count).sum();
    assert!(
        total_app_windows.abs_diff(everything.len()) <= 2,
        "live window count drift between calls: {total_app_windows} vs {}",
        everything.len()
    );
    assert!(apps.iter().all(|app| app.window_count == app.windows.len()));

    let environment = inspect_environment(&connection, root).expect("environment");
    assert!(environment.desktop_count >= 1);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_read_only_inspection_session_serves_the_neutral_model() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // The diagnostic dumps must work where no window manager owns the
    // display, so the inspection session skips the probe.
    let session = tessera_backend_x11::registry()
        .select_inspection()
        .expect("a read-only inspection session");
    let facet = session.inspection().expect("the inspection facet");

    let windows = facet
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Redacted,
            },
            &WindowRuleSet::default(),
        )
        .expect("windows");
    assert!(
        windows.iter().all(|window| window.title == REDACTED_TITLE),
        "a redacted dump never leaks a title"
    );

    let environment = facet.environment().expect("environment");
    assert!(environment.desktop_count >= 1);

    let apps = facet
        .apps(InspectionScope::All, &WindowRuleSet::default())
        .expect("apps");
    assert!(apps.iter().all(|app| app.window_count == app.windows.len()));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn unknown_frame_extents_are_reported_as_unknown_not_zero() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{
        AtomEnum, ConnectionExt as _, CreateWindowAux, PropMode, WindowClass,
    };
    use x11rb::wrapper::ConnectionExt as _;

    let (connection, screen_num) = common::connect();
    let root = connection.setup().roots[screen_num].root;
    let extents_atom = connection
        .intern_atom(false, b"_NET_FRAME_EXTENTS")
        .expect("intern")
        .reply()
        .expect("atom")
        .atom;
    let window = connection.generate_id().expect("window id");
    connection
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            40,
            40,
            300,
            200,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new(),
        )
        .expect("create window");
    connection.map_window(window).expect("map window");
    connection.flush().expect("flush");
    let inspect = || {
        inspect_windows_with_rules(&connection, root, true, true, &WindowRuleSet::default())
            .expect("windows")
            .into_iter()
            .find(|info| info.id == u64::from(window))
    };
    // xfwm4-4.20.0 frames the client and publishes its extents
    // (`src/client.c:2035`).
    assert!(
        wait_for(|| inspect().is_some_and(|info| info
            .frame_extents
            .is_some_and(|extents| extents != FrameExtents::default()))),
        "xfwm4 never framed the window: {:?}",
        inspect()
    );
    let framed = inspect().expect("the framed window");
    let decorations = framed.frame_extents.expect("known extents");

    // Absent, then malformed (two items): unknown, not an undecorated frame.
    connection
        .delete_property(window, extents_atom)
        .expect("delete")
        .check()
        .expect("deleted");
    let absent = inspect().expect("the window");
    connection
        .change_property32(
            PropMode::REPLACE,
            window,
            extents_atom,
            AtomEnum::CARDINAL,
            &[1, 2],
        )
        .expect("set")
        .check()
        .expect("set");
    let malformed = inspect().expect("the window");
    connection
        .destroy_window(window)
        .expect("destroy")
        .check()
        .ok();

    for unknown in [&absent, &malformed] {
        assert_eq!(unknown.frame_extents, None, "{unknown:?}");
        // The frame leaves the unknown decorations out.
        assert_eq!(
            (unknown.frame.width(), unknown.frame.height()),
            (
                framed.frame.width() - decorations.horizontal(),
                framed.frame.height() - decorations.vertical()
            ),
            "{unknown:?}"
        );
    }
}
