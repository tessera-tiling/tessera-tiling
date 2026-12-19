// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live X11/Xfwm4 `InspectionFacet` and title redaction contract verification.
//!
//! Verifies:
//! 1. `InspectionFacet` reports populated `EnvironmentDebugInfo`, `MonitorDebugInfo`, and
//!    `WindowDebugInfo` for mapped X11 windows on Xfwm4:
//!    - With `redact_titles = true`, client window titles are replaced by `REDACTED_TITLE` (`"<redacted>"`).
//!    - With `redact_titles = false`, client window titles preserve exact unredacted values.
//!    - Inspects environment properties (`desktop_count`, `monitors`, `window_manager`).
//! 2. Missing `WM_CLASS` and `_NET_WM_NAME` / `WM_NAME` properties fall back cleanly:
//!    - The window's application group falls back to `UNKNOWN_APP` (`"<unknown>"`).
//!    - Missing class and instance report empty strings without failing or panicking inspection.
//!    - Missing title reports empty string or `<redacted>` when redacted.

use crate::common;

use common::live_window::LiveWindow;
use common::wait_for;
use tessera_backend::{InspectionFacet, REDACTED_TITLE, UNKNOWN_APP};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_core::rules::WindowRuleSet;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn inspection_facet_environment_and_window_redaction_contract() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let expected_title = "Secret Private Notes";
    let fixture = LiveWindow::builder(expected_title.as_bytes())
        .utf8_title()
        .class(b"tessera-test-inst\0TesseraTestClass\0")
        .at(80, 80)
        .min_size(200, 150)
        .map();

    let session = tessera_backend_x11::registry()
        .select_inspection()
        .expect("select inspection session");
    let facet: &dyn InspectionFacet = session
        .inspection()
        .expect("session must provide InspectionFacet");

    // 1. Verify EnvironmentDebugInfo reporting
    let environment = facet.environment().expect("query environment debug info");
    assert!(
        environment.desktop_count >= 1,
        "desktop_count must be at least 1, got {}",
        environment.desktop_count
    );
    assert!(
        !environment.monitors.is_empty(),
        "monitors must not be empty"
    );
    for monitor in &environment.monitors {
        assert!(
            monitor.frame.width() > 0 && monitor.frame.height() > 0,
            "monitor {} has invalid frame {:?}",
            monitor.name,
            monitor.frame
        );
    }
    let wm = environment
        .window_manager
        .as_deref()
        .expect("Xfwm4 environment must report window_manager name");
    assert!(
        wm.to_lowercase().contains("xfwm4"),
        "the profile runs xfwm4, the environment reports {wm:?}"
    );

    // 2. Wait until fixture window is visible in inspection
    let rules = WindowRuleSet::default();
    let find_fixture = |redact: bool| -> Option<tessera_backend::WindowDebugInfo> {
        let windows = facet
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: if redact {
                        TitleVisibility::Redacted
                    } else {
                        TitleVisibility::Visible
                    },
                },
                &rules,
            )
            .ok()?;
        windows
            .into_iter()
            .find(|w| w.id == u64::from(fixture.window))
    };

    assert!(
        wait_for(common::DEADLINE, || find_fixture(false).is_some()),
        "fixture window {:#x} never appeared in inspection windows",
        fixture.window
    );

    // 3. Verify unredacted inspection preserves exact title and class info
    let unredacted_window = find_fixture(false).expect("fixture window unredacted");
    assert_eq!(
        unredacted_window.title, expected_title,
        "unredacted inspection must preserve the exact window title"
    );
    assert_eq!(unredacted_window.app_name, "TesseraTestClass");
    assert_eq!(unredacted_window.application_instance, "tessera-test-inst");
    assert!(
        unredacted_window.frame.width() > 0 && unredacted_window.frame.height() > 0,
        "window must have valid positive dimensions"
    );

    // 4. Verify redacted inspection replaces title with REDACTED_TITLE
    let redacted_window = find_fixture(true).expect("fixture window redacted");
    assert_eq!(
        redacted_window.title, REDACTED_TITLE,
        "redacted inspection must replace window title with REDACTED_TITLE ('{}')",
        REDACTED_TITLE
    );
    assert_eq!(
        redacted_window.app_name, "TesseraTestClass",
        "redaction must preserve class metadata"
    );
    assert_eq!(
        redacted_window.application_instance, "tessera-test-inst",
        "redaction must preserve instance metadata"
    );

    // 5. Verify AppDebugInfo grouping contains the window under its class group
    let apps = facet
        .apps(InspectionScope::All, &rules)
        .expect("query apps");
    let test_app = apps
        .iter()
        .find(|app| app.name == "TesseraTestClass" || app.id == "tesseratestclass");
    assert!(
        test_app.is_some(),
        "fixture app group must be present in inspected apps: {apps:?}"
    );
    let test_app = test_app.unwrap();
    assert!(
        test_app.windows.contains(&u64::from(fixture.window)),
        "app group windows must contain fixture window id"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn inspection_facet_missing_wm_class_and_name_fallback_contract() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    // Fixture with NO title and NO WM_CLASS properties
    let fixture = LiveWindow::builder(b"")
        .untitled()
        .at(80, 80)
        .min_size(200, 150)
        .map();

    let session = tessera_backend_x11::registry()
        .select_inspection()
        .expect("select inspection session");
    let facet: &dyn InspectionFacet = session
        .inspection()
        .expect("session must provide InspectionFacet");
    let rules = WindowRuleSet::default();

    let find_fixture = |redact: bool| -> Option<tessera_backend::WindowDebugInfo> {
        let windows = facet
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: if redact {
                        TitleVisibility::Redacted
                    } else {
                        TitleVisibility::Visible
                    },
                },
                &rules,
            )
            .ok()?;
        windows
            .into_iter()
            .find(|w| w.id == u64::from(fixture.window))
    };

    assert!(
        wait_for(common::DEADLINE, || find_fixture(false).is_some()),
        "classless/nameless window {:#x} never appeared in inspection windows",
        fixture.window
    );

    // 1. Verify WindowDebugInfo with missing class/instance falls back cleanly
    let window_info = find_fixture(false).expect("classless window info");
    assert_eq!(
        window_info.app_name, "",
        "missing WM_CLASS must report empty string in WindowDebugInfo::app_name"
    );
    assert_eq!(
        window_info.application_instance, "",
        "missing WM_CLASS must report empty string in WindowDebugInfo::application_instance"
    );
    assert_eq!(
        window_info.title, "",
        "missing title must report empty string when unredacted"
    );

    // 2. Verify with redaction requested
    let redacted_info = find_fixture(true).expect("classless window info redacted");
    assert_eq!(
        redacted_info.title, REDACTED_TITLE,
        "even an untitled window gets REDACTED_TITLE when title redaction is requested"
    );
    assert_eq!(redacted_info.app_name, "");
    assert_eq!(redacted_info.application_instance, "");

    // 3. Verify AppDebugInfo groups classless windows under UNKNOWN_APP ("<unknown>")
    let apps = facet
        .apps(InspectionScope::All, &rules)
        .expect("query apps");
    let unknown_app = apps.iter().find(|app| app.name == UNKNOWN_APP);
    assert!(
        unknown_app.is_some(),
        "missing WM_CLASS windows must be grouped under UNKNOWN_APP ('{UNKNOWN_APP}'); found: {apps:?}"
    );
    let unknown_app = unknown_app.unwrap();
    assert_eq!(
        unknown_app.id, "",
        "UNKNOWN_APP group must have an empty string id"
    );
    assert!(
        unknown_app.windows.contains(&u64::from(fixture.window)),
        "UNKNOWN_APP group must contain classless window id {:#x}",
        fixture.window
    );
}
