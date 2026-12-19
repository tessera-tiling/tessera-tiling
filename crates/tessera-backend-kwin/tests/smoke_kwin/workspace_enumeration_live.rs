// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Live KWin check for workspace enumeration (`kwin-wayland` profile, Tier 4).

use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_backend::capabilities::BackendOperation;
use tessera_backend::registry::BackendFactory;
use tessera_backend_kwin::{KWinWaylandAdapter, Timeouts};

use crate::origin::AdmitOwnerOrigin;
use crate::{kwin_live, test_env};

/// Against the shipped script in a live KWin: the count the driver answers is the count KWin
/// reports. `TESSERA_LIVE_DESKTOPS` carries KWin's own number, read by the caller over D-Bus.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_live_kwin_script_answers_with_the_desktop_count_kwin_reports() {
    if !test_env::require_profile("workspace_enumeration live", &["kwin-wayland"]) {
        return;
    }

    let Ok(raw_expected) = std::env::var("TESSERA_LIVE_DESKTOPS") else {
        test_env::unrun(
            "workspace_enumeration live",
            "TESSERA_LIVE_DESKTOPS",
            "TESSERA_LIVE_DESKTOPS not set",
        );
        return;
    };
    let expected: usize = raw_expected.parse().expect("a number");
    let (client, _service) =
        kwin_live::serving_with_origin(Timeouts::default(), Arc::new(AdmitOwnerOrigin));
    let adapter = KWinWaylandAdapter::with_client(client);
    let deadline = Instant::now() + Duration::from_secs(90);
    while !adapter
        .probe()
        .operations()
        .contains(BackendOperation::WorkspaceEnumerate)
    {
        assert!(
            Instant::now() < deadline,
            "the script never announced itself"
        );
        std::thread::sleep(Duration::from_millis(250));
    }
    let driver = adapter.open_inspection().expect("the session");
    driver.snapshot().expect("the live snapshot");
    let facet = driver.workspace_enumeration().expect("the facet");
    let workspaces = facet.workspaces().expect("workspaces");
    let active = facet.active().expect("active");
    println!(
        "kwin driver workspace enumeration: count={} active={}",
        workspaces.len(),
        active.raw()
    );
    assert_eq!(workspaces.len(), expected);
    assert!(workspaces.contains(&active));
}
