// SPDX-License-Identifier: GPL-3.0-or-later
//! Minimal AX element handle storage backed by [`tessera_backend::TopLevelTracker`].
//!
//! `AXUIElement` has no public integer window id, so macOS maps opaque element handles to
//! [`WindowId`]s while delegating top-level window seeding, tombstoning, and lifecycle rules to
//! [`TopLevelTracker`].

use tessera_backend::{TopLevelTracker, WindowId};

/// One tracked window: the id Tessera knows it by, plus the platform element handle.
#[derive(Clone)]
pub(crate) struct Entry<E> {
    pub(crate) id: WindowId,
    pub(crate) pid: u32,
    pub(crate) app_id: String,
    pub(crate) element: E,
}

/// Opaque element handle table paired with [`TopLevelTracker`] for top-level membership rules.
pub(crate) struct TrackedWindows<E> {
    next: u64,
    entries: Vec<Entry<E>>,
    /// Handles removed while an enumeration was in flight, so a stale listing that ends after
    /// `destroyed` resolves the element to the same `WindowId` and hits the tracker's tombstone.
    retired: Vec<(E, WindowId)>,
    tracker: TopLevelTracker<WindowId>,
}

impl<E> Default for TrackedWindows<E> {
    fn default() -> Self {
        Self {
            next: 0,
            entries: Vec::new(),
            retired: Vec::new(),
            tracker: TopLevelTracker::default(),
        }
    }
}

impl<E> TrackedWindows<E> {
    pub(crate) fn entries(&self) -> &[Entry<E>] {
        &self.entries
    }

    pub(crate) fn get(&self, id: WindowId) -> Option<&Entry<E>> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub(crate) fn id_of(&self, matches: impl Fn(&E) -> bool) -> Option<WindowId> {
        self.entries
            .iter()
            .find(|entry| matches(&entry.element))
            .map(|entry| entry.id)
    }

    fn next_id(&mut self) -> WindowId {
        self.next += 1;
        WindowId::new(self.next)
    }

    /// Marks `element` as a seen top-level window and returns its `WindowId`.
    pub(crate) fn seen(
        &mut self,
        pid: u32,
        app_id: &str,
        element: E,
        same: impl Fn(&E, &E) -> bool,
    ) -> WindowId {
        let id = if let Some(entry) = self.entries.iter().find(|e| same(&e.element, &element)) {
            entry.id
        } else {
            let id = if let Some(pos) = self.retired.iter().position(|(el, _)| same(el, &element)) {
                self.retired.swap_remove(pos).1
            } else {
                self.next_id()
            };
            self.entries.push(Entry {
                id,
                pid,
                app_id: app_id.to_owned(),
                element,
            });
            id
        };
        self.tracker.seen(id);
        id
    }

    /// Stops tracking `id`; returns whether `TopLevelTracker` reports it as destroyed.
    pub(crate) fn destroyed(&mut self, id: WindowId) -> bool {
        if let Some(index) = self.entries.iter().position(|entry| entry.id == id) {
            let entry = self.entries.swap_remove(index);
            if self.tracker.in_flight() {
                self.retired.push((entry.element, entry.id));
            }
        }
        self.tracker.destroyed(id)
    }

    /// Stops tracking every window of `pid`; returns the ids `TopLevelTracker` reports destroyed.
    pub(crate) fn remove_pid(&mut self, pid: u32) -> Vec<WindowId> {
        let (gone, kept) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition::<Vec<_>, _>(|entry| entry.pid == pid);
        self.entries = kept;
        let in_flight = self.tracker.in_flight();
        let mut reported = Vec::new();
        for entry in gone {
            let id = entry.id;
            if in_flight {
                self.retired.push((entry.element, id));
            }
            if self.tracker.destroyed(id) {
                reported.push(id);
            }
        }
        reported
    }

    pub(crate) fn begin_enumeration(&mut self) {
        self.tracker.begin_enumeration();
    }

    pub(crate) fn abort_enumeration(&mut self) {
        self.tracker.abort_enumeration();
        if !self.tracker.in_flight() {
            self.retired.clear();
        }
    }

    /// Resolves handles for a scan and seeds [`TopLevelTracker`]; returns `(scanned, unmatched)`
    /// ids (in scan order for `scanned`, so parallel `off_list` flags stay aligned). Any
    /// tombstoned handle is dropped from `entries` and excluded from `known`.
    pub(crate) fn seed_scan(
        &mut self,
        fresh: Vec<(u32, String, E)>,
        same: impl Fn(&E, &E) -> bool,
    ) -> (Vec<WindowId>, Vec<WindowId>) {
        let mut slots: Vec<Option<Entry<E>>> = std::mem::take(&mut self.entries)
            .into_iter()
            .map(Some)
            .collect();
        let mut scanned = Vec::with_capacity(fresh.len());
        let mut listed = Vec::with_capacity(fresh.len());
        for (pid, app_id, element) in fresh {
            let known = slots
                .iter()
                .position(|slot| slot.as_ref().is_some_and(|e| same(&e.element, &element)));
            let entry = match known {
                Some(index) => {
                    let previous = slots[index].take().expect("the slot was taken");
                    Entry {
                        id: previous.id,
                        pid,
                        app_id,
                        element,
                    }
                }
                None => {
                    let retired_id = self
                        .retired
                        .iter()
                        .find(|(el, _)| same(el, &element))
                        .map(|(_, id)| *id);
                    let id = retired_id.unwrap_or_else(|| self.next_id());
                    Entry {
                        id,
                        pid,
                        app_id,
                        element,
                    }
                }
            };
            scanned.push(entry.id);
            listed.push(entry);
        }
        let mut unmatched: Vec<Entry<E>> = slots.into_iter().flatten().collect();
        let unmatched_ids: Vec<WindowId> = unmatched.iter().map(|entry| entry.id).collect();
        self.entries.append(&mut listed);
        self.entries.append(&mut unmatched);

        self.tracker.seed(scanned.iter().copied(), |_| true);
        let tracker = &self.tracker;
        self.entries.retain(|entry| tracker.is_known(entry.id));
        if !self.tracker.in_flight() {
            self.retired.clear();
        }
        (scanned, unmatched_ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: u32 = 10;
    const SECOND: u32 = 20;

    #[test]
    fn a_window_the_scan_missed_keeps_its_id() {
        let mut windows = TrackedWindows::default();
        let listed = windows.seen(1, "app", FIRST, |a, b| a == b);
        let concurrent = windows.seen(1, "app", SECOND, |a, b| a == b);

        windows.begin_enumeration();
        let (scanned, unmatched) =
            windows.seed_scan(vec![(1, "app".to_owned(), FIRST)], |a, b| a == b);

        assert_eq!(scanned, vec![listed]);
        assert_eq!(unmatched, vec![concurrent]);
        assert_eq!(windows.get(concurrent).map(|e| e.element), Some(SECOND));
    }

    #[test]
    fn a_window_destroyed_during_enumeration_is_tombstoned_and_not_reseeded() {
        let mut windows = TrackedWindows::default();
        let id = windows.seen(1, "app", FIRST, |a, b| a == b);

        windows.begin_enumeration();
        assert!(windows.destroyed(id));
        assert!(windows.get(id).is_none());

        let (scanned, _) = windows.seed_scan(vec![(1, "app".to_owned(), FIRST)], |a, b| a == b);
        assert_eq!(scanned, vec![id]);
        assert!(windows.get(id).is_none(), "tombstone must block stale seed");
        assert!(!windows.destroyed(id));
    }

    #[test]
    fn remove_pid_returns_only_known_ids_and_tombstones_during_enumeration() {
        let mut windows = TrackedWindows::default();
        let first = windows.seen(1, "a", FIRST, |a, b| a == b);
        let other = windows.seen(2, "b", SECOND, |a, b| a == b);
        let second = windows.seen(1, "a", 30, |a, b| a == b);

        windows.begin_enumeration();
        let mut gone = windows.remove_pid(1);
        gone.sort_by_key(|id| id.raw());

        assert_eq!(gone, vec![first, second]);
        assert_eq!(windows.entries().len(), 1);
        assert_eq!(windows.get(other).map(|e| e.pid), Some(2));

        windows.seed_scan(vec![(1, "a".to_owned(), FIRST)], |a, b| a == b);
        assert!(windows.get(first).is_none(), "pid detach tombstoned");
    }

    #[test]
    fn an_aborted_enumeration_clears_retired_handles_and_tombstones() {
        let mut windows = TrackedWindows::default();
        let id = windows.seen(1, "app", FIRST, |a, b| a == b);

        windows.begin_enumeration();
        assert!(windows.destroyed(id));
        windows.abort_enumeration();

        windows.begin_enumeration();
        let (scanned, _) = windows.seed_scan(vec![(1, "app".to_owned(), FIRST)], |a, b| a == b);
        assert_eq!(windows.entries().len(), 1);
        assert!(windows.get(scanned[0]).is_some());
    }
}
