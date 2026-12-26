// SPDX-License-Identifier: GPL-3.0-or-later
//! Event-invalidated snapshot cache for bridge and IPC session drivers.

use std::sync::{Mutex, MutexGuard};

use crate::error::BackendError;
use crate::events::BackendEvent;
use crate::facets::Snapshot;
use crate::registry::BackendTick;

#[derive(Debug, Default)]
struct CacheState {
    /// Bumped by every [`SnapshotCache::clear`]. A read that started under an older
    /// generation was overtaken by a mutation and must not be stored.
    generation: u64,
    last: Option<Snapshot>,
}

/// Remembers the last validated [`Snapshot`] for non-structural event ticks.
#[derive(Debug, Default)]
pub struct SnapshotCache {
    state: Mutex<CacheState>,
}

impl SnapshotCache {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Locks the state. A poisoned lock is recovered: the state is plain data that stays
    /// consistent across a panic, so dropping the cache would only hide the panic.
    fn lock(&self) -> MutexGuard<'_, CacheState> {
        self.state.lock().unwrap_or_else(|poisoned| {
            tracing::warn!("snapshot cache mutex poisoned; recovering its state");
            poisoned.into_inner()
        })
    }

    /// Whether nothing is cached.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.lock().last.is_none()
    }

    /// Stores a freshly read [`Snapshot`] unconditionally. Test-only: production stores go
    /// through [`Self::tick_with`], which rejects reads overtaken by a [`Self::clear`].
    #[cfg(test)]
    fn store(&self, snapshot: &Snapshot) {
        self.lock().last = Some(snapshot.clone());
    }

    fn store_if_generation(&self, generation: u64, snapshot: &Snapshot) {
        let mut state = self.lock();
        if state.generation == generation {
            state.last = Some(snapshot.clone());
        }
    }

    /// Drops the cached [`Snapshot`] and invalidates any read still in flight.
    pub fn clear(&self) {
        let mut state = self.lock();
        state.generation = state.generation.wrapping_add(1);
        state.last = None;
    }

    /// Runs a session mutation with the cache dropped before and after it, so a snapshot
    /// read concurrently with the mutation cannot outlive it.
    pub fn invalidating<T>(&self, mutate: impl FnOnce() -> T) -> T {
        self.clear();
        let outcome = mutate();
        self.clear();
        outcome
    }

    /// Runs one [`BackendTick`], reusing the cached [`Snapshot`] when `events` is
    /// non-empty and none of its events [`invalidates_inventory`](BackendEvent::invalidates_inventory).
    pub fn tick_with(
        &self,
        drain_events: impl FnOnce() -> Result<Vec<BackendEvent>, BackendError>,
        read_snapshot: impl FnOnce() -> Result<Snapshot, BackendError>,
    ) -> Result<BackendTick, BackendError> {
        let events = drain_events()?;
        let only_transient =
            !events.is_empty() && events.iter().all(|event| !event.invalidates_inventory());
        let generation = {
            let state = self.lock();
            if only_transient && let Some(cached) = state.last.clone() {
                return Ok(BackendTick {
                    events,
                    snapshot: Some(cached),
                    no_inventory: false,
                    failures: Vec::new(),
                });
            }
            state.generation
        };
        let read = read_snapshot();
        match &read {
            Ok(snapshot) => self.store_if_generation(generation, snapshot),
            Err(_) => self.clear(),
        }
        Ok(BackendTick::from_read(events, read))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facets::OutputId;
    use crate::facets::OutputInfo;
    use crate::facets::ShortcutAction;
    use std::sync::atomic::AtomicUsize;
    use std::sync::atomic::Ordering;
    use tessera_core::WorkspaceId;
    use tessera_core::geometry::Rect;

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
    fn poisoned_mutex_is_recovered_instead_of_silently_ignored() {
        let cache = SnapshotCache::new();
        let poisoner = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = cache.state.lock().expect("lock");
            panic!("poison the cache mutex");
        }));
        assert!(poisoner.is_err());
        assert!(cache.state.is_poisoned());

        cache.store(&dummy_snapshot(None, false));
        assert_eq!(
            reads_on_transient_tick(&cache),
            0,
            "store must work after poison"
        );

        cache.clear();
        assert_eq!(
            reads_on_transient_tick(&cache),
            1,
            "clear must work after poison"
        );
    }
}
