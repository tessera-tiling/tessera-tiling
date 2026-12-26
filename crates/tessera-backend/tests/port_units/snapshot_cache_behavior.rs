// SPDX-License-Identifier: GPL-3.0-or-later
use super::snapshot_cache::{dummy_snapshot, reads_on_transient_tick};
use tessera_backend::{BackendError, BackendEvent, Snapshot, SnapshotCache};

use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use tessera_backend::facets::ShortcutAction;
use tessera_backend::registry::ObservationStage;
use tessera_core::layout::WindowId;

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
