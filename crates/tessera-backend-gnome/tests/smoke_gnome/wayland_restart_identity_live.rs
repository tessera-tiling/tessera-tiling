// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! What an extension restart must not change, against the shipped `extension.js` in a real GNOME
//! Shell: the identity and scale of each monitor, and the place of a dialog relative to its
//! parent. Outside the `gnome-wayland` live session the tests report UNRUN and do nothing.

use std::path::Path;

use tessera_backend::facets::OutputInfo;
use tessera_backend::registry::BackendFactory;
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::doubles::gnome_live;
use tessera_backend_test_support::assert_eq;
use tessera_core::geometry::RationalScale;
use tessera_core::layout::WindowId;
use tessera_core::observed::ParentRelation;

use crate::test_env;
use gnome_live::{Client, connect, inspected_titled, reload_extension, socket, wait_for};

/// One child window: whether it reads as modal, its place relative to its parent and its size.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Child {
    modal: Option<bool>,
    offset: (i32, i32),
    size: (u32, u32),
}

/// Everything read over one connection, which ends when this returns.
fn read(main: &str, children: [&str; 2]) -> (Vec<(OutputInfo, RationalScale)>, [Child; 2]) {
    let (mut client, _epoch) = connect(&socket());
    let mut last = None;
    let children = wait_for("the windows to rest", || {
        let parent = inspected_titled(&mut client, main);
        let now = children.map(|title| {
            let child = inspected_titled(&mut client, title);
            assert_eq!(
                ParentRelation::from(child.parent),
                ParentRelation::Parent(WindowId::new(parent.id)),
                "{title} names its parent"
            );
            Child {
                modal: child.state.modal,
                offset: (
                    child.frame.x - parent.frame.x,
                    child.frame.y - parent.frame.y,
                ),
                size: (child.frame.width, child.frame.height),
            }
        });
        let placed = parent.frame.width > 0 && now.iter().all(|c| c.size.0 > 0 && c.size.1 > 0);
        let rested = placed && last.as_ref() == Some(&now);
        last = Some(now.clone());
        rested.then_some(now)
    });

    let adapter = GnomeWaylandAdapter::with_client(client);
    let driver = adapter.open(&adapter.probe()).expect("a driver");
    let geometry = driver.output_geometry().expect("output geometry offered");
    let mut outputs: Vec<_> = driver
        .output_enumeration()
        .expect("output enumeration offered")
        .outputs()
        .expect("the outputs are read")
        .into_iter()
        .map(|info| {
            let scale = geometry.scale(info.output).expect("the scale is read");
            (info, scale)
        })
        .collect();
    outputs.sort_by_key(|(info, _)| info.output);
    (outputs, children)
}

/// Returns whether every monitor has an EDID identity: without one, none was compared.
fn assert_a_restart_changes_nothing(
    name: &str,
    spawn: impl FnOnce(&Path, &str, &str, &str) -> Client,
) -> bool {
    let dir = tempfile::tempdir().unwrap();
    let titles = ["main", "modal", "transient"].map(|part| format!("tessera-{name}-{part}"));
    let [main, modal, transient] = titles.each_ref().map(String::as_str);
    let _windows = spawn(dir.path(), main, modal, transient);

    let before = read(main, [modal, transient]);
    assert!(!before.0.is_empty(), "the Shell reports a monitor");
    for (info, scale) in &before.0 {
        let connector = info.connector.as_deref().expect("a connector");
        println!(
            "{name}: {connector} id={:?} scale={scale:?} edid={}",
            info.output,
            info.identity.is_some()
        );
    }
    println!("{name}: {:?}", before.1);
    assert_eq!(
        before.1.each_ref().map(|child| child.modal),
        [Some(true), Some(false)],
        "the modal dialog and the plain transient"
    );

    reload_extension();

    assert_eq!(read(main, [modal, transient]), before);
    before.0.iter().all(|(info, _)| info.identity.is_some())
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn monitors_and_wayland_dialogs_are_the_same_after_an_extension_restart() {
    if !test_env::require_profile("wayland_restart_identity_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let identified =
        assert_a_restart_changes_nothing("identity-wayland", |dir, main, modal, transient| {
            Client::spawn_modal(&[], dir, main, modal, transient)
        });
    if !identified {
        test_env::unrun(
            "wayland_restart_identity_live",
            "a monitor with an EDID",
            "the rest is the same after the restart, but no EDID identity was compared",
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn monitors_and_xwayland_dialogs_are_the_same_after_an_extension_restart() {
    if !test_env::require_profile("wayland_restart_identity_live", &["gnome-wayland"]) {
        return;
    }
    if !gnome_live::x11_display_known() {
        test_env::unrun(
            "wayland_restart_identity_live",
            "Xwayland",
            "the session names no X11 display",
        );
    }
    let _exclusive = crate::exclusive();
    assert_a_restart_changes_nothing("identity-xwayland", |dir, main, modal, transient| {
        Client::spawn_modal_x11(&[], dir, main, modal, transient)
    });
}
