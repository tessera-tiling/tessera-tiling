// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use super::*;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use tessera_backend::events::BackendEvent;
use tessera_backend::facets::OutputId;
use tessera_backend::facets::OutputInfo;
use tessera_backend::facets::ShortcutAction;
use tessera_backend::facets::Snapshot;
use tessera_backend::*;
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

pub(super) fn dummy_snapshot(
    workspace_names: Option<Vec<String>>,
    disconnected_output: bool,
) -> Snapshot {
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
fn a_transient_event_batch_reuses_the_cached_snapshot_without_rereading() {
    let cache = SnapshotCache::new();
    let reads = AtomicUsize::new(0);

    // First tick (empty heartbeat) populates the cache.
    let first = cache
        .tick_with(
            || Ok(Vec::new()),
            || {
                reads.fetch_add(1, Ordering::SeqCst);
                Ok(dummy_snapshot(Some(vec!["1".into()]), false))
            },
        )
        .expect("first tick");
    assert!(first.snapshot.is_some());
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    // Second tick with only ShortcutTriggered reuses the cached snapshot.
    let second = cache
        .tick_with(
            || {
                Ok(vec![BackendEvent::ShortcutTriggered(
                    ShortcutAction::CycleLayoutForward,
                )])
            },
            || {
                reads.fetch_add(1, Ordering::SeqCst);
                Ok(dummy_snapshot(Some(vec!["1".into()]), false))
            },
        )
        .expect("second tick");
    assert!(second.snapshot.is_some());
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    // Third tick with WindowAppeared refreshes the snapshot.
    let third = cache
        .tick_with(
            || Ok(vec![BackendEvent::WindowAppeared(WindowId::new(7))]),
            || {
                reads.fetch_add(1, Ordering::SeqCst);
                Ok(dummy_snapshot(None, true))
            },
        )
        .expect("third tick");
    assert!(third.snapshot.is_some());
    assert_eq!(reads.load(Ordering::SeqCst), 2);
}

fn shortcut_batch() -> Vec<BackendEvent> {
    vec![BackendEvent::ShortcutTriggered(
        ShortcutAction::CycleLayoutForward,
    )]
}

/// Counts how many reads a following transient-only tick performs (0 = served from cache).
pub(super) fn reads_on_transient_tick(cache: &SnapshotCache) -> usize {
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
fn clear_during_read_prevents_storing_the_stale_snapshot() {
    let cache = SnapshotCache::new();

    // A mutation clears the cache while this tick's read is in flight.
    cache
        .tick_with(
            || Ok(vec![BackendEvent::OutputsChanged]),
            || {
                cache.clear();
                Ok(dummy_snapshot(None, false))
            },
        )
        .expect("tick");

    assert_eq!(
        reads_on_transient_tick(&cache),
        1,
        "the pre-clear snapshot must not have been stored"
    );
}

#[test]
fn store_after_no_concurrent_clear_is_kept() {
    let cache = SnapshotCache::new();
    cache
        .tick_with(
            || Ok(vec![BackendEvent::OutputsChanged]),
            || Ok(dummy_snapshot(None, false)),
        )
        .expect("tick");
    assert_eq!(reads_on_transient_tick(&cache), 0);
}

fn populate(cache: &SnapshotCache) {
    cache
        .tick_with(|| Ok(Vec::new()), || Ok(dummy_snapshot(None, false)))
        .expect("populating tick");
}

#[test]
fn a_mutation_after_a_populating_tick_forces_the_next_transient_tick_to_reread() {
    let cache = SnapshotCache::new();
    populate(&cache);
    // Control: without a mutation a transient-only tick is served from the cache, so the
    // re-read below can only come from the mutation.
    assert_eq!(reads_on_transient_tick(&cache), 0);

    cache.invalidating(|| ());

    assert_eq!(
        reads_on_transient_tick(&cache),
        1,
        "the mutation must drop the cache"
    );
    assert_eq!(
        reads_on_transient_tick(&cache),
        0,
        "the re-read repopulates the cache"
    );
}

#[test]
fn a_snapshot_stored_while_a_mutation_runs_does_not_outlive_it() {
    let cache = SnapshotCache::new();

    // Simulates a read that stores its snapshot mid-mutation (sequentially, so no thread
    // race is needed); the clear after the mutation must still drop it.
    cache.invalidating(|| populate(&cache));

    assert_eq!(reads_on_transient_tick(&cache), 1);
}
