// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{ReadFailure, WindowId};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

/// Keeps an unlisted open window only while its rectangle can still be read.
#[must_use]
pub const fn should_keep_open_window(already_accounted: bool, rectangle_readable: bool) -> bool {
    !already_accounted && rectangle_readable
}

/// Action after a failed window read.
#[derive(Debug, PartialEq, Eq)]
pub enum ReadRetention {
    Gone,
    Replay,
    Omit,
}

/// Resolve the failure against the last read and an optional liveness probe.
pub fn failed_read(
    failure: ReadFailure,
    has_state: bool,
    is_gone: impl FnOnce() -> bool,
) -> ReadRetention {
    if matches!(failure, ReadFailure::Gone) || (matches!(failure, ReadFailure::Other) && is_gone())
    {
        ReadRetention::Gone
    } else if has_state {
        ReadRetention::Replay
    } else {
        ReadRetention::Omit
    }
}

/// Tracks unreadable windows until they recover, disappear, or reach the hold limit.
#[derive(Default)]
pub struct StaleWatch {
    since: HashMap<WindowId, Instant>,
    released: HashSet<WindowId>,
}

impl StaleWatch {
    /// Update the stale inventory and return the windows still held.
    pub fn held(&mut self, stale: HashSet<WindowId>, now: Instant) -> HashSet<WindowId> {
        self.since.retain(|id, _| stale.contains(id));
        self.released.retain(|id| stale.contains(id));
        stale
            .into_iter()
            .filter(|id| {
                let since = *self.since.entry(*id).or_insert(now);
                let holds =
                    now.saturating_duration_since(since) < tessera_core::ops::STALE_HOLD_LIMIT;
                if !holds {
                    self.released.insert(*id);
                }
                holds
            })
            .collect()
    }

    /// Return released windows in identity order.
    pub fn released(&self) -> Vec<WindowId> {
        let mut released: Vec<_> = self.released.iter().copied().collect();
        released.sort_unstable();
        released
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tessera_core::ops::STALE_HOLD_LIMIT;

    #[test]
    fn failed_read_retention_contract() {
        assert_eq!(
            failed_read(ReadFailure::Gone, true, || panic!("unneeded probe")),
            ReadRetention::Gone
        );
        assert_eq!(
            failed_read(ReadFailure::Transient, true, || panic!("unneeded probe")),
            ReadRetention::Replay
        );
        assert_eq!(
            failed_read(ReadFailure::Transient, false, || panic!("unneeded probe")),
            ReadRetention::Omit
        );
        assert_eq!(
            failed_read(ReadFailure::Other, true, || true),
            ReadRetention::Gone
        );
        assert_eq!(
            failed_read(ReadFailure::Other, true, || false),
            ReadRetention::Replay
        );
        assert_eq!(
            failed_read(ReadFailure::Other, false, || false),
            ReadRetention::Omit
        );
    }

    #[test]
    fn stale_watch_releases_in_order_and_resets_on_recovery() {
        let mut watch = StaleWatch::default();
        let now = Instant::now();
        let first = WindowId::new(1);
        let second = WindowId::new(2);
        let stale = HashSet::from([second, first]);
        assert_eq!(watch.held(stale.clone(), now), stale);
        assert_eq!(
            watch.held(
                stale.clone(),
                now + STALE_HOLD_LIMIT - Duration::from_millis(1)
            ),
            stale
        );
        assert!(watch.held(stale.clone(), now + STALE_HOLD_LIMIT).is_empty());
        assert_eq!(watch.released(), vec![first, second]);
        assert!(
            watch
                .held(
                    stale.clone(),
                    now + STALE_HOLD_LIMIT + Duration::from_millis(1)
                )
                .is_empty()
        );
        assert!(
            watch
                .held(HashSet::new(), now + STALE_HOLD_LIMIT)
                .is_empty()
        );
        assert!(watch.released().is_empty());
        assert_eq!(
            watch.held(
                stale.clone(),
                now + STALE_HOLD_LIMIT + Duration::from_millis(1)
            ),
            stale
        );
    }
}
