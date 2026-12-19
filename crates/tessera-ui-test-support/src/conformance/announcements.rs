// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared conformance probe for [`ScreenReaderAnnouncer`].

use std::sync::{Arc, Mutex};

use crate::ScreenReaderAnnouncer;
use crate::toolkit::component::Live;

/// Shared test probe implementing [`ScreenReaderAnnouncer`] and recording every
/// `(text, politeness)` announcement in order.
#[derive(Clone, Debug, Default)]
pub struct RecordedAnnouncements {
    entries: Arc<Mutex<Vec<(String, Live)>>>,
}

impl RecordedAnnouncements {
    /// Creates an empty announcement probe.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of all recorded `(text, politeness)` announcements.
    #[must_use]
    pub fn snapshot(&self) -> Vec<(String, Live)> {
        self.entries.lock().expect("announcements lock").clone()
    }

    /// Drains and returns all recorded `(text, politeness)` announcements.
    pub fn take(&self) -> Vec<(String, Live)> {
        std::mem::take(&mut *self.entries.lock().expect("announcements lock"))
    }

    /// Returns `true` when no announcements have been recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.lock().expect("announcements lock").is_empty()
    }
}

impl ScreenReaderAnnouncer for RecordedAnnouncements {
    fn announce(&self, text: &str, politeness: Live) {
        self.entries
            .lock()
            .expect("announcements lock")
            .push((text.to_owned(), politeness));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_records_and_drains_announcements_in_order() {
        let probe = RecordedAnnouncements::new();
        assert!(probe.is_empty());

        probe.announce("Layout changed to Tall", Live::Polite);
        probe.announce("Permission missing", Live::Assertive);
        assert!(!probe.is_empty());

        assert_eq!(
            probe.snapshot(),
            vec![
                ("Layout changed to Tall".to_owned(), Live::Polite),
                ("Permission missing".to_owned(), Live::Assertive),
            ]
        );
        assert_eq!(probe.take().len(), 2);
        assert!(probe.is_empty());
    }
}
