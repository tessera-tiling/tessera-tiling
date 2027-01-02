// SPDX-License-Identifier: GPL-3.0-or-later
use super::policy::bare;
use super::state::DecorationState;
use super::*;
use tessera_i18n::shipped_locales;

#[test]
fn every_refusal_reason_is_localized_in_every_shipped_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for reason in DecorationRefusal::ALL {
            let id = decoration_refusal_id(reason);
            for count in [1, 3] {
                let mut args = tessera_i18n::FluentArgs::new();
                args.set("count", count);
                let text = localizer.text_with(id, &args);
                assert_ne!(text, id, "{locale}: missing {id}");
                assert!(!text.trim().is_empty(), "{locale}: empty {id}");
            }
        }
    }
}

#[test]
fn extents_whose_sum_wraps_are_not_bare() {
    let max = i32::MAX as u32;
    assert!(!bare(FrameExtents::new(max, 1, max, 1)));
    assert!(bare(FrameExtents::default()));
}

/// The loop wakes when a decoration job is due: the settle wait
/// of an unconfirmed hide, a rehide's backoff, a refused or failed
/// change's retry. A confirmed bare frame and a permanent refusal wait
/// for nothing.
#[test]
fn each_timed_decoration_job_is_a_deadline() {
    let start = Instant::now();
    let mut policy = DecorationPolicy::default();
    let mut wants: HashMap<WindowId, (Want, Option<tessera_core::geometry::Insets>)> = [
        (1, Want::Restore),
        (2, Want::Hide),
        (3, Want::Hide),
        (4, Want::Hide),
        (5, Want::Hide),
    ]
    .map(|(window, want)| (WindowId::new(window), (want, None)))
    .into();
    assert_eq!(policy.next_deadline(&wants), None);

    let at = |millis| start + Duration::from_millis(millis);
    policy.windows.insert(
        WindowId::new(1),
        DecorationState::Hidden {
            sent: at(100),
            confirmed: false,
            rehides: 0,
        },
    );
    assert_eq!(policy.next_deadline(&wants), Some(at(100) + HIDE_SETTLE));

    policy.windows.insert(
        WindowId::new(2),
        DecorationState::Failed {
            wanted: Decorations::Hidden,
            attempts: 1,
            retry_at: at(300),
        },
    );
    assert_eq!(policy.next_deadline(&wants), Some(at(300)));

    policy.windows.insert(
        WindowId::new(3),
        DecorationState::Refused {
            reason: DecorationRefusal::Fullscreen,
            attempts: 1,
            retry_at: Some(at(50)),
        },
    );
    assert_eq!(policy.next_deadline(&wants), Some(at(50)));

    policy.windows.clear();
    policy.windows.insert(
        WindowId::new(4),
        DecorationState::Refused {
            reason: DecorationRefusal::ClientSide,
            attempts: 1,
            retry_at: None,
        },
    );
    policy.windows.insert(
        WindowId::new(5),
        DecorationState::Hidden {
            sent: at(0),
            confirmed: true,
            rehides: 0,
        },
    );
    assert_eq!(
        policy.next_deadline(&wants),
        None,
        "a confirmed bare frame and a permanent refusal wait for nothing"
    );

    // The client decorated itself again: the rehide waits for its backoff.
    wants.insert(
        WindowId::new(5),
        (
            Want::Hide,
            Some(tessera_core::geometry::Insets {
                top: 24,
                right: 2,
                bottom: 2,
                left: 2,
            }),
        ),
    );
    assert_eq!(policy.next_deadline(&wants), Some(at(0) + backoff(0)));
}

/// A state `request` never acts on for what the window wants keeps no
/// deadline: a past instant would hide every later one (`min`).
#[test]
fn a_state_the_policy_never_acts_on_has_no_deadline() {
    let start = Instant::now();
    let at = |millis| start + Duration::from_millis(millis);
    let mut policy = DecorationPolicy::default();
    // A fullscreen window whose restore failed: Failed + Keep.
    policy.windows.insert(
        WindowId::new(1),
        DecorationState::Failed {
            wanted: Decorations::Restored,
            attempts: 1,
            retry_at: at(0),
        },
    );
    // Refused hide, window now wants Restore.
    policy.windows.insert(
        WindowId::new(2),
        DecorationState::Refused {
            reason: DecorationRefusal::Fullscreen,
            attempts: 1,
            retry_at: Some(at(0)),
        },
    );
    // Unconfirmed hide, extents unknown, window wants Hide.
    policy.windows.insert(
        WindowId::new(3),
        DecorationState::Hidden {
            sent: at(0),
            confirmed: false,
            rehides: 0,
        },
    );
    policy.windows.insert(
        WindowId::new(4),
        DecorationState::Failed {
            wanted: Decorations::Hidden,
            attempts: 0,
            retry_at: at(9_000),
        },
    );
    let wants: HashMap<WindowId, (Want, Option<tessera_core::geometry::Insets>)> = [
        (1, Want::Keep),
        (2, Want::Restore),
        (3, Want::Hide),
        (4, Want::Hide),
    ]
    .map(|(window, want)| (WindowId::new(window), (want, None)))
    .into();
    assert_eq!(policy.next_deadline(&wants), Some(at(9_000)));
}

#[test]
fn a_retry_waits_longer_each_time_up_to_a_bound() {
    assert_eq!(backoff(0), Duration::from_secs(1));
    assert_eq!(backoff(1), Duration::from_secs(2));
    assert_eq!(backoff(6), Duration::from_secs(64));
    assert_eq!(backoff(40), Duration::from_secs(64));
}

/// The inventory a policy learns from: each `(window, extents)` is listed.
fn listing(windows: &[(u64, Option<FrameExtents>)]) -> tessera_backend::Snapshot {
    let frame = tessera_core::geometry::Rect::new(0, 0, 100, 100).unwrap();
    tessera_backend::Snapshot {
        screen: frame,
        active_window: None,
        windows: windows
            .iter()
            .map(|&(window, extents)| tessera_backend::WindowInfo {
                window: WindowId::new(window),
                frame,
                client: frame,
                extents,
                state: tessera_backend_test_support::ordinary(),
                membership: tessera_core::WorkspaceId::new(0).into(),
                output: None,
            })
            .collect(),
        workspace: tessera_core::WorkspaceId::new(0),
        workspaces: Vec::new(),
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: Vec::new(),
        workspace_keys: Vec::new(),
        outputs: Vec::new(),
    }
}

/// A window the inventory stops listing loses its state and extents; a
/// listed one keeps them, a listed one without extents keeps the last
/// ones it had.
#[test]
fn observe_drops_the_windows_the_inventory_no_longer_lists() {
    let new = FrameExtents::new(1, 1, 1, 1);
    let mut policy = DecorationPolicy::default();
    for window in [1, 2, 3] {
        policy
            .windows
            .insert(WindowId::new(window), DecorationState::Shown);
    }

    let _ = policy.observe(&listing(&[(2, Some(new)), (3, None)]));

    let mut kept: Vec<_> = policy.windows.keys().copied().collect();
    kept.sort_by_key(|window| window.raw());
    assert_eq!(kept, [WindowId::new(2), WindowId::new(3)]);
}

/// The inventory that shows a hide applied moves the frame: a
/// reconciliation that follows it before the flush must find a fresh budget.
#[test]
fn a_hide_confirmed_by_the_inventory_does_not_spend_the_frame_order_budget() {
    use std::time::{Duration, Instant};
    use tessera_core::layout::Placement;

    let (_dir, mut app) = crate::wiring::session_helpers::session_with_config("");
    let window = WindowId::new(1);
    let tile = tessera_core::geometry::Rect::new(0, 0, 100, 100).unwrap();
    let mut snapshot = listing(&[(1, Some(FrameExtents::new(1, 1, 1, 1)))]);
    snapshot.windows[0].frame = tessera_core::geometry::Rect::new(0, 0, 80, 100).unwrap();
    app.decorations.windows.insert(
        window,
        DecorationState::Hidden {
            sent: Instant::now(),
            confirmed: false,
            rehides: 0,
        },
    );
    app.frames.conciliator.plan_frames(&[Placement {
        window,
        frame: tile,
    }]);
    app.frames.capture(&snapshot);
    let observed = app.frames.observed().to_vec();
    let none = HashSet::new();
    let t0 = Instant::now();
    for millis in [0, 500, 1000] {
        let at = t0 + Duration::from_millis(millis);
        app.frames.conciliator.reconcile(&observed, &none, at);
    }

    snapshot.windows[0].extents = Some(FrameExtents::default());
    app.capture(&snapshot);
    let observed = app.frames.observed().to_vec();
    let r = app
        .frames
        .conciliator
        .reconcile(&observed, &none, t0 + Duration::from_millis(1010));

    assert_eq!(r.corrections.len(), 1, "{r:?}");
}
