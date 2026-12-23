// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::{BackendError, BackendEvent, Snapshot, SnapshotCache};

use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use tessera_backend::facets::OutputId;
use tessera_backend::facets::OutputInfo;
use tessera_backend::facets::ShortcutAction;
use tessera_backend::registry::ObservationStage;
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

fn dummy_snapshot(workspace_names: Option<Vec<String>>, disconnected_output: bool) -> Snapshot {
    let frame = if disconnected_output {
        None
    } else {
        Some(Rect::new(0, 0, 1920, 1080).expect("output frame"))
    };

    Snapshot {
        screen: Rect::new(0, 0, 1920, 1080).expect("screen"),
        active_window: None,
        windows: Vec::new(),
        workspace: WorkspaceId::new(0),
        workspaces: vec![WorkspaceId::new(0)],
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: workspace_names.unwrap_or_default(),
        workspace_keys: Vec::new(),
        outputs: vec![OutputInfo {
            identity: None,
            physical_size: tessera_core::PhysicalSize::Unknown(
                tessera_core::PhysicalUnknown::Unsupported,
            ),
            output: OutputId::new(1),
            name: "eDP-1".into(),
            frame,
            primary: true,
            connected: !disconnected_output,
            connector: None,
        }],
    }
}

#[test]
fn snapshot_error_clears_cache_and_reports_failure() {
    let cache = SnapshotCache::new();
    let snapshot = dummy_snapshot(None, false);
    prime(&cache, snapshot);

    let tick = cache
        .tick_with(
            || Ok(vec![BackendEvent::WindowDisappeared(WindowId::new(1))]),
            || Err(BackendError::malformed("snapshot", "failed")),
        )
        .expect("tick succeeds with failure record");

    assert!(tick.snapshot.is_none());
    assert_eq!(tick.failures.len(), 1);
    assert_eq!(tick.failures[0].stage, ObservationStage::Snapshot);

    // Cache was cleared, so subsequent transient tick must re-read
    let reads = AtomicUsize::new(0);
    let _ = cache.tick_with(
        || {
            Ok(vec![BackendEvent::ShortcutTriggered(
                ShortcutAction::CycleLayoutForward,
            )])
        },
        || {
            reads.fetch_add(1, Ordering::SeqCst);
            Ok(dummy_snapshot(None, false))
        },
    );
    assert_eq!(reads.load(Ordering::SeqCst), 1);
}

#[test]
fn clear_drops_cached_snapshot() {
    let cache = SnapshotCache::new();
    let snapshot = dummy_snapshot(Some(vec!["Ws1".into()]), false);
    prime(&cache, snapshot);

    cache.clear();

    let reads = AtomicUsize::new(0);
    let tick = cache
        .tick_with(
            || {
                Ok(vec![BackendEvent::ShortcutTriggered(
                    ShortcutAction::CycleLayoutForward,
                )])
            },
            || {
                reads.fetch_add(1, Ordering::SeqCst);
                Ok(dummy_snapshot(None, false))
            },
        )
        .expect("tick");
    assert!(tick.snapshot.is_some());
    assert_eq!(reads.load(Ordering::SeqCst), 1);
}

fn shortcut_batch() -> Vec<BackendEvent> {
    vec![BackendEvent::ShortcutTriggered(
        ShortcutAction::CycleLayoutForward,
    )]
}

/// Counts how many reads a following transient-only tick performs (0 = served from cache).
fn reads_on_transient_tick(cache: &SnapshotCache) -> usize {
    let reads = AtomicUsize::new(0);
    cache
        .tick_with(
            || Ok(shortcut_batch()),
            || {
                reads.fetch_add(1, Ordering::SeqCst);
                Ok(dummy_snapshot(None, false))
            },
        )
        .expect("tick");
    reads.load(Ordering::SeqCst)
}

#[test]
fn session_invalidated_and_snapshot_ready_bypass_the_cache() {
    use tessera_core::handle::SessionEpoch;

    use tessera_backend::events::SessionInvalidation;

    for event in [
        BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason: SessionInvalidation::EventLoss,
        },
        BackendEvent::SnapshotReady {
            epoch: SessionEpoch::initial(),
            sequence: 1,
        },
    ] {
        let cache = SnapshotCache::new();
        prime(&cache, dummy_snapshot(None, false));
        let reads = AtomicUsize::new(0);
        cache
            .tick_with(
                || Ok(vec![event]),
                || {
                    reads.fetch_add(1, Ordering::SeqCst);
                    Ok(dummy_snapshot(None, false))
                },
            )
            .expect("tick");
        assert_eq!(reads.load(Ordering::SeqCst), 1, "{event:?} must re-read");
    }
}

#[test]
fn empty_batch_rereads_even_with_a_cached_snapshot() {
    let cache = SnapshotCache::new();
    prime(&cache, dummy_snapshot(None, false));
    let reads = AtomicUsize::new(0);
    cache
        .tick_with(
            || Ok(Vec::new()),
            || {
                reads.fetch_add(1, Ordering::SeqCst);
                Ok(dummy_snapshot(None, false))
            },
        )
        .expect("tick");
    assert_eq!(reads.load(Ordering::SeqCst), 1);
}

#[test]
fn invalidating_clears_before_and_after_the_mutation() {
    let cache = SnapshotCache::new();
    prime(&cache, dummy_snapshot(None, false));

    let outcome = cache.invalidating(|| {
        // Before the mutation: cache already dropped.
        assert_eq!(reads_on_transient_tick(&cache), 1);
        // A tick racing with the mutation stores a pre-mutation snapshot.
        prime(&cache, dummy_snapshot(None, false));
        7
    });

    assert_eq!(outcome, 7);
    assert_eq!(
        reads_on_transient_tick(&cache),
        1,
        "snapshot stored during the mutation must be dropped afterwards"
    );
}

fn prime(cache: &SnapshotCache, snapshot: Snapshot) {
    cache
        .tick_with(|| Ok(Vec::new()), || Ok(snapshot))
        .expect("prime cache");
}
