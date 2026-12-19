// SPDX-License-Identifier: GPL-3.0-or-later
//! Screen-reader announcement adapter for Qt / Kirigami.

use tessera_ui::ScreenReaderAnnouncer;
use tessera_ui::toolkit::component::Live;
#[cfg(test)]
use tessera_ui_test_support::conformance::RecordedAnnouncements;

use crate::platform::bridge::{Announcement, announce};

/// [`ScreenReaderAnnouncer`] adapter for Qt / Kirigami accessible announcements.
///
/// Forwards announcements to the live QML bridge when a window is open and optionally records
/// them into an attached [`RecordedAnnouncements`] probe for headless conformance tests.
#[derive(Clone, Debug, Default)]
pub struct QtScreenReaderAnnouncer {
    #[cfg(test)]
    probe: Option<RecordedAnnouncements>,
}

impl QtScreenReaderAnnouncer {
    /// Creates a live Qt screen-reader announcer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            #[cfg(test)]
            probe: None,
        }
    }

    /// Creates an announcer that records every announcement into `probe`.
    #[cfg(test)]
    #[must_use]
    pub const fn with_probe(probe: RecordedAnnouncements) -> Self {
        Self { probe: Some(probe) }
    }
}

impl ScreenReaderAnnouncer for QtScreenReaderAnnouncer {
    fn announce(&self, text: &str, politeness: Live) {
        #[cfg(test)]
        if let Some(probe) = &self.probe {
            probe.announce(text, politeness);
        }
        if !text.is_empty() {
            announce(Announcement::Toast {
                message: text.to_owned(),
                error: matches!(politeness, Live::Assertive),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qt_screen_reader_announcer_records_into_probe() {
        let probe = RecordedAnnouncements::new();
        let announcer = QtScreenReaderAnnouncer::with_probe(probe.clone());
        announcer.announce("Tall layout active", Live::Polite);
        announcer.announce("Permission missing", Live::Assertive);

        assert_eq!(
            probe.take(),
            vec![
                ("Tall layout active".to_owned(), Live::Polite),
                ("Permission missing".to_owned(), Live::Assertive),
            ]
        );
    }
}
