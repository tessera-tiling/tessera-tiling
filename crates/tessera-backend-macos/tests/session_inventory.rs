// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspection shares observed inventories without repeating Accessibility enumeration.

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use tessera_backend::WindowId;
use tessera_backend::registry::{BackendError, SessionDriver};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_macos::client::AxWindowSnapshot;
use tessera_backend_macos::mock::{MockAxClient, ax_window};
use tessera_backend_macos::{AxClient, AxNotification, MacOsAxSession};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;
use tessera_core::rules::WindowRuleSet;

/// Blocks until the inventory worker has landed what it was asked to read.
fn settle(session: &MacOsAxSession<MockAxClient>) {
    assert!(session.wait_inventory_idle(std::time::Instant::now() + Duration::from_secs(5)));
}

fn window(id: u64) -> AxWindowSnapshot {
    AxWindowSnapshot {
        pid: Some(42),
        executable: "Example".to_owned(),
        app_name: "Example App".to_owned(),
        title: format!("Document {id}"),
        frame: Rect::new(0, 0, 1200, 900).expect("frame"),
        ..ax_window(id)
    }
}

/// At login or with the lid closed the system lists no display for a while. That is a real
/// session state, not a malformed reply: the session reports no inventory (the app waits)
/// and reads again once a display returns.
#[test]
fn a_session_without_a_display_reports_no_inventory_and_recovers() {
    let client = Arc::new(MockAxClient::default());
    let displays = client.displays().expect("default display");
    client.set_displays(Vec::new());
    let session = MacOsAxSession::new(client.clone());
    assert!(matches!(session.snapshot(), Err(BackendError::NoInventory)));
    let tick = session.tick().expect("no display is a tick, not an error");
    assert!(tick.snapshot.is_none());
    assert!(tick.failures.is_empty(), "the app waits for a display");

    client.set_displays(displays);
    assert_eq!(
        session.snapshot().expect("display is back").outputs.len(),
        1
    );
}

#[test]
fn unchanged_observed_inventory_needs_no_inspection_enumeration() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1));
    let session = MacOsAxSession::new(client.clone());
    session.snapshot().expect("observed inventory");
    let reads = client.windows_calls();
    let inspection = session.inspection().expect("inspection");
    let rules = WindowRuleSet::default();

    for _ in 0..30 {
        let windows = inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::ManagedOnly,
                    titles: TitleVisibility::Visible,
                },
                &rules,
            )
            .expect("windows");
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].title, "Document 1");
        let apps = inspection
            .apps(InspectionScope::ManagedOnly, &rules)
            .expect("apps");
        assert_eq!(apps[0].window_count, 1);
        assert_eq!(
            client.windows_calls(),
            reads,
            "unchanged means no AX enumeration"
        );
    }

    let floating = WindowRuleSet {
        floating_rules: vec![tessera_core::rules::WindowRule::new("Example")],
        floating_is_blacklist: true,
        ..WindowRuleSet::default()
    };
    let windows = inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Redacted,
            },
            &floating,
        )
        .expect("new rules");
    assert_eq!(
        windows[0].placement,
        tessera_core::rules::WindowPlacementClass::Floating,
        "rules still evaluated on each inspection"
    );
    assert_ne!(windows[0].title, "Document 1", "redaction still applied");
    assert_eq!(client.windows_calls(), reads);
}

#[test]
fn notifications_refresh_inspection_even_after_events_are_drained() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1));
    let session = MacOsAxSession::new(client.clone());
    session.snapshot().expect("initial inventory");
    let inspection = session.inspection().expect("inspection");
    let rules = WindowRuleSet::default();

    client.add_window(window(2));
    client.emit(AxNotification::WindowCreated(WindowId::new(2)));
    session.events().expect("drain creation");
    settle(&session);
    assert_eq!(
        inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &rules
            )
            .expect("created")
            .len(),
        2
    );

    let mut changed = window(1);
    changed.title = "Renamed".to_owned();
    client.add_window(changed);
    client.emit(AxNotification::WindowMetadataChanged(WindowId::new(1)));
    settle(&session);
    let windows = inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("renamed");
    assert_eq!(
        windows.iter().find(|w| w.id == 1).expect("first").title,
        "Renamed"
    );

    client.remove_window(WindowId::new(2));
    client.emit(AxNotification::WindowDestroyed(WindowId::new(2)));
    session.events().expect("drain destruction");
    settle(&session);
    let windows = inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("removed");
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].id, 1);
}

#[test]
fn heartbeat_repairs_missed_notifications_without_a_second_inspection_read() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    session.snapshot().expect("initial inventory");
    client.add_window(window(2));
    clock.advance(Duration::from_secs(3));
    assert!(common::tick_until_snapshot(&session).snapshot.is_some());
    let reads = client.windows_calls();
    let windows = session
        .inspection()
        .expect("inspection")
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &WindowRuleSet::default(),
        )
        .expect("repaired");
    assert_eq!(windows.len(), 2);
    assert_eq!(client.windows_calls(), reads);
}

#[test]
fn polling_sessions_inspect_fresh_windows_without_notifications() {
    let client = Arc::new(MockAxClient::new());
    client.add_window(window(1));
    let session = MacOsAxSession::new(client.clone());
    session.snapshot().expect("initial inventory");
    client.add_window(window(2));
    let windows = session
        .inspection()
        .expect("inspection")
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &WindowRuleSet::default(),
        )
        .expect("fresh");
    assert_eq!(windows.len(), 2);
}

#[test]
fn revoked_permission_never_serves_cached_windows() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1));
    let session = MacOsAxSession::new(client.clone());
    session.snapshot().expect("initial inventory");
    client.set_trusted(false);
    assert!(matches!(
        session.inspection().expect("inspection").windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible
            },
            &WindowRuleSet::default()
        ),
        Err(BackendError::PermissionRequired { .. })
    ));
    client.remove_window(WindowId::new(1));
    client.set_trusted(true);
    let windows = session
        .inspection()
        .expect("inspection")
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &WindowRuleSet::default(),
        )
        .expect("new grant");
    assert!(windows.is_empty());
}
#[test]
fn inspection_serves_the_last_inventory_while_expired_refreshes_run_and_fail() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    let inspection = session.inspection().expect("inspection");
    let rules = WindowRuleSet::default();
    inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("initial");
    settle(&session);
    assert_eq!(
        inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &rules
            )
            .expect("read")
            .len(),
        1
    );

    client.add_window(window(2));
    clock.advance(Duration::from_secs(3));
    client.set_windows_failing(true);
    // The worker's refresh fails; the caller still gets the last list, never an error.
    assert_eq!(
        inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &rules
            )
            .expect("stale")
            .len(),
        1
    );
    settle(&session);
    assert_eq!(
        inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &rules
            )
            .expect("stale")
            .len(),
        1
    );
    client.set_windows_failing(false);
    // Still stale, so this call asks again; the next one sees the result.
    inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("asks again");
    settle(&session);
    assert_eq!(
        inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &rules
            )
            .expect("retry")
            .len(),
        2
    );
    settle(&session);
    let reads = client.windows_calls();
    inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("unchanged");
    assert_eq!(client.windows_calls(), reads);
}

#[test]
fn an_empty_observed_inventory_is_not_served_to_inspection() {
    let client = Arc::new(MockAxClient::observable());
    let session = MacOsAxSession::new(client.clone());
    session.snapshot().expect("empty inventory");
    client.add_window(window(1));
    let inspection = session.inspection().expect("inspection");
    let rules = WindowRuleSet::default();
    inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("asks the worker");
    settle(&session);
    let windows = inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("windows");
    assert_eq!(windows.len(), 1, "windows opened before any notification");
}

#[test]
fn reusing_snapshot_reads_no_ax_while_fresh_and_asks_the_worker_after_expiry() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    session.snapshot().expect("observed inventory");
    settle(&session);
    let reads = client.windows_calls();

    client.add_window(window(2));
    let fresh = session.snapshot_reusing_inventory().expect("fresh");
    assert_eq!(client.windows_calls(), reads, "fresh cache: no AX read");
    assert!(fresh.windows.iter().all(|w| w.window.raw() != 2));

    clock.advance(Duration::from_secs(3));
    let expired = session.snapshot_reusing_inventory().expect("expired");
    assert!(
        expired.windows.iter().all(|w| w.window.raw() != 2),
        "old list now"
    );
    settle(&session);
    assert_eq!(client.windows_calls(), reads + 1, "the worker read it");
    let later = session.snapshot_reusing_inventory().expect("later");
    assert!(later.windows.iter().any(|w| w.window.raw() == 2));
}

#[test]
fn stale_or_absent_inventory_is_never_read_on_the_calling_thread() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    let deadline = || std::time::Instant::now() + Duration::from_secs(5);
    assert!(session.wait_inventory_idle(deadline()));
    let rules = WindowRuleSet::default();
    let inspection = session.inspection().expect("inspection");
    let here = client.windows_calls_on_current_thread();

    // Absent (the seed read is published to the tick, not cached): the caller gets what was
    // last published and the worker is asked for a refresh.
    assert_eq!(
        inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &rules
            )
            .expect("absent")
            .len(),
        1
    );
    assert!(session.wait_inventory_idle(deadline()));

    // Stale: the old list is served at once; the worker alone reads the new one.
    client.add_window(window(2));
    clock.advance(Duration::from_secs(3));
    assert_eq!(
        inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &rules
            )
            .expect("stale")
            .len(),
        1
    );
    assert!(session.snapshot_reusing_inventory().is_ok());
    assert!(session.wait_inventory_idle(deadline()));
    assert_eq!(
        client.windows_calls_on_current_thread(),
        here,
        "no AX enumeration on the calling thread"
    );
    assert_eq!(
        inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &rules
            )
            .expect("fresh")
            .len(),
        2
    );
}

/// Accessibility reads full screen (`AXFullScreen`) but has no public zoom state, so the
/// inventory reports maximized as unsupported instead of a guessed `false`; a known fullscreen
/// window is never maximized.
#[test]
fn inventory_reports_fullscreen_known_and_maximized_unsupported() {
    use tessera_core::observed::{Observed, Unobserved};

    let client = Arc::new(MockAxClient::default());
    client.add_window(AxWindowSnapshot {
        fullscreen: true,
        ..window(1)
    });
    client.add_window(window(2));
    let session = MacOsAxSession::new(client.clone());
    let snapshot = session.snapshot().expect("inventory");
    let state_of = |id| {
        snapshot
            .windows
            .iter()
            .find(|w| w.window == WindowId::new(id))
            .expect("listed")
            .state
    };
    let fullscreen = state_of(1);
    let ordinary = state_of(2);

    assert_eq!(fullscreen.fullscreen, Observed::Known(true));
    assert_eq!(fullscreen.maximized, Observed::Known(false));
    assert_eq!(ordinary.fullscreen, Observed::Known(false));
    assert_eq!(
        ordinary.maximized,
        Observed::Unknown(Unobserved::Unsupported)
    );
}

/// Listing is observation, not a managed-verdict projection: a modal window the core
/// verdict leaves unmanaged is still listed, with its observed modal state.
#[test]
fn inventory_lists_a_modal_window_the_verdict_leaves_unmanaged() {
    let client = Arc::new(MockAxClient::default());
    client.add_window(AxWindowSnapshot {
        modal: true,
        ..window(1)
    });
    client.add_window(window(2));
    let session = MacOsAxSession::new(client.clone());
    let snapshot = session.snapshot().expect("inventory");
    let ids: Vec<_> = snapshot.windows.iter().map(|w| w.window).collect();
    assert!(ids.contains(&WindowId::new(1)), "{ids:?}");
    assert!(ids.contains(&WindowId::new(2)), "{ids:?}");
}

/// The inspection carries the OS fullscreen fact to the Windows list: a listed
/// fullscreen window reports it, so the badge reads fullscreen, never floating.
#[test]
fn inspection_carries_the_fullscreen_fact_of_a_listed_window() {
    use tessera_core::observed::Observed;

    let client = Arc::new(MockAxClient::default());
    client.add_window(AxWindowSnapshot {
        fullscreen: true,
        ..window(1)
    });
    client.add_window(window(2));
    let session = MacOsAxSession::new(client.clone());
    let inspection = session.inspection().expect("inspection");
    let windows = inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &WindowRuleSet::default(),
        )
        .expect("read");
    let fact_of = |id| {
        windows
            .iter()
            .find(|w| w.id == id)
            .expect("listed")
            .fullscreen
    };
    assert_eq!(fact_of(1), Observed::Known(true));
    assert_eq!(fact_of(2), Observed::Known(false));
}

/// The snapshot names each open window it leaves out, so a window in neither list is closed. A
/// window of an app that never answered is open as far as anybody knows.
#[test]
fn a_closed_window_is_not_elsewhere_and_a_window_that_never_answered_is() {
    let client = Arc::new(MockAxClient::default());
    client.add_window(window(1));
    client.add_window(window(2));
    client.track_unread_window(WindowId::new(3));
    let session = MacOsAxSession::new(client.clone());
    let elsewhere = || session.snapshot().expect("snapshot").elsewhere;
    assert_eq!(elsewhere().known(), Some(&vec![WindowId::new(3)]));
    client.remove_window(WindowId::new(2));
    assert_eq!(elsewhere().known(), Some(&vec![WindowId::new(3)]));
    assert!(
        !session.lists_every_window(),
        "a new process has not met the windows of other Spaces"
    );
}

/// Without the grant nothing is listed, and a remembered list is older than the newest window:
/// neither says that a window is closed.
#[test]
fn an_inventory_that_was_not_read_now_does_not_say_which_windows_are_closed() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1));
    let session = MacOsAxSession::new(client.clone());
    let reused = session.snapshot_reusing_inventory().expect("remembered");
    assert_eq!(reused.elsewhere.known(), None);
    client.set_trusted(false);
    let untrusted = session.snapshot().expect("displays alone");
    assert_eq!(untrusted.elsewhere.known(), None);
}

/// The list the worker reads and a tick publishes says the same as a direct snapshot.
#[test]
fn a_published_inventory_names_the_windows_it_leaves_out() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1));
    client.track_unread_window(WindowId::new(3));
    let session = MacOsAxSession::new(client.clone());
    let published = session.tick().expect("tick").snapshot.expect("inventory");
    assert_eq!(published.elsewhere.known(), Some(&vec![WindowId::new(3)]));
}
