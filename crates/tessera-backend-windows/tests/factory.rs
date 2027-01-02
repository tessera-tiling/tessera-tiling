// SPDX-License-Identifier: GPL-3.0-or-later
//! The factory declares its identity, probes through its opener and shares the caller's clock.

use std::sync::Arc;
use std::time::Duration;

use tessera_backend::BackendEvent;
use tessera_backend::SessionFacts;
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::registry::{BackendFactory, SupportTier, UnavailableReason};
use tessera_backend::timing::PICK_TIMEOUT;
use tessera_backend_test_support::FakeClock;
use tessera_backend_windows::fake::FakeWin32Client;
use tessera_backend_windows::{Win32CallError, WindowsUser32Factory};

fn fake_factory() -> WindowsUser32Factory<FakeWin32Client> {
    WindowsUser32Factory::with_opener(
        || Ok(Arc::new(FakeWin32Client::new())),
        Arc::new(FakeClock::new()),
    )
}

#[test]
fn a_process_name_rule_names_the_window_of_the_session() {
    // The console a live session floats with `process_name:` only floats when the session names
    // the owning process, as the other adapters do.
    let client = Arc::new(FakeWin32Client::new());
    client.insert_monitor(tessera_backend_windows::types::MonitorInfoRecord {
        edid: None,
        monitor_id: 1,
        name: r"\\.\DISPLAY1".into(),
        friendly_name: None,
        monitor_rect: tessera_backend_windows::types::RawRect::new(0, 0, 2560, 1440),
        work_area: tessera_backend_windows::types::RawRect::new(0, 0, 2560, 1400),
        is_primary: true,
        dpi_x: 96,
        dpi_y: 96,
        size_mm: None,
    });
    client.insert_window(tessera_backend_windows::types::Win32WindowRecord {
        hwnd: tessera_backend_windows::types::Hwnd::new(7),
        title: "Windows PowerShell".into(),
        class_name: "CASCADIA_HOSTING_WINDOW_CLASS".into(),
        process_id: 424_242,
        is_visible: true,
        is_minimized: false,
        is_maximized: false,
        window_rect: tessera_backend_windows::types::RawRect::new(0, 0, 800, 600),
        extended_frame_bounds: tessera_backend_windows::types::RawRect::new(0, 0, 800, 600),
        desktop_id: tessera_core::observed::Observed::Known(None),
        monitor_id: 1,
    });
    client.set_process_image(
        424_242,
        r"C:\Program Files\WindowsApps\Microsoft.WindowsTerminal_8wekyb3d8bbwe\WindowsTerminal.exe",
    );
    let factory = WindowsUser32Factory::with_opener(
        move || Ok(Arc::clone(&client)),
        Arc::new(FakeClock::new()),
    );
    let session = factory.open(&factory.probe()).expect("the fake opens");
    let snapshot = session.snapshot().expect("the fake snapshots");
    let metadata = session
        .window_metadata(snapshot.windows[0].window, None)
        .expect("the read")
        .expect("the fake lists the window");
    let executable = session
        .application_name_provider()
        .expect("the session names applications")
        .executable_name(metadata.pid.expect("the record names its process"))
        .unwrap_or_default();
    let identity = tessera_core::WindowIdentity {
        class: metadata.class.as_str().into(),
        executable: executable.as_str().into(),
        class_field: factory.primary_identity_field(),
        ..tessera_core::WindowIdentity::default()
    }
    .application_identity();
    let rule =
        tessera_core::rules::WindowRule::with_selector(tessera_core::model::RuleSelector::new(
            tessera_core::model::IdentityField::ProcessName,
            "WindowsTerminal.exe",
        ));
    assert!(rule.matches(&identity, tessera_core::model::WindowRole::Normal, None));
}

#[test]
fn factory_and_client_share_the_caller_clock() {
    let clock = FakeClock::new();
    let factory = WindowsUser32Factory::with_opener(
        || Ok(Arc::new(FakeWin32Client::new())),
        Arc::new(clock.clone()),
    );
    let session = factory.open(&factory.probe()).expect("the fake opens");
    session
        .picker()
        .expect("the fake client picks")
        .begin_pick()
        .expect("begin");

    clock.advance(PICK_TIMEOUT + Duration::from_secs(1));

    assert_eq!(
        session.events().expect("events"),
        [BackendEvent::PickCancelled]
    );
}

#[test]
fn the_factory_serves_only_windows_sessions() {
    let factory = fake_factory();
    assert_eq!(factory.serves(&SessionFacts::default()), cfg!(windows));
}

#[test]
fn a_client_that_cannot_open_makes_the_probe_unavailable() {
    let factory = WindowsUser32Factory::<FakeWin32Client>::with_opener(
        || Err(Win32CallError::from_code(5, "no hooks")),
        Arc::new(FakeClock::new()),
    );
    let probe = factory.probe();
    assert!(matches!(
        probe.reason(),
        Some(UnavailableReason::ClientStartFailed { .. })
    ));
    assert!(factory.open(&probe).is_err());
}

#[test]
fn a_client_that_opens_makes_the_probe_available() {
    let factory = fake_factory();
    let probe = factory.probe();
    assert!(probe.is_available());
    assert!(factory.open(&probe).is_ok());
}

#[test]
fn the_probe_offers_no_workspace_move_the_system_would_refuse() {
    let factory = fake_factory();
    let probe = factory.probe();
    assert!(
        !probe
            .operations()
            .contains(BackendOperation::WindowWorkspaceMove)
    );
    assert!(probe.degraded_operations().is_empty());
}

#[test]
fn windows_factory_declares_aliases_tier_and_wm_class() {
    let factory = WindowsUser32Factory::new(
        Arc::new(FakeWin32Client::default()),
        Arc::new(FakeClock::new()),
    );
    assert!(factory.aliases().contains(&"windows"));
    assert!(factory.aliases().contains(&"win32"));
    assert_eq!(factory.support_tier(), SupportTier::Verified);
    assert_eq!(
        factory.primary_identity_field(),
        tessera_core::IdentityField::WmClass
    );
}
#[test]
fn a_failed_open_is_retried_and_a_successful_client_is_retained() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let attempts = Arc::new(AtomicUsize::new(0));
    let factory = WindowsUser32Factory::<FakeWin32Client>::with_opener(
        {
            let attempts = attempts.clone();
            move || {
                if attempts.fetch_add(1, Ordering::SeqCst) == 0 {
                    Err(Win32CallError::from_code(5, "first open fails"))
                } else {
                    Ok(Arc::new(FakeWin32Client::new()))
                }
            }
        },
        Arc::new(FakeClock::new()),
    );

    assert!(!factory.probe().is_available());
    assert!(factory.probe().is_available());
    let probe = factory.probe();
    assert!(factory.open(&probe).is_ok());
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
}
