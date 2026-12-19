// SPDX-License-Identifier: GPL-3.0-or-later
//! Notification strategies shared by the tests that wire a `Notifier` by hand.

use std::cell::RefCell;

use tessera_ui::hud::HudNotice;
use tessera_ui::{NotificationError, NotificationStrategy};

/// Keeps the body of every message it was asked to show.
#[derive(Default)]
pub struct Recorder(pub RefCell<Vec<String>>);

impl NotificationStrategy for Recorder {
    fn try_deliver(&self, _: &str, content: &HudNotice) -> Result<(), NotificationError> {
        self.0.borrow_mut().push(content.text.clone());
        Ok(())
    }
}

/// Shows nothing and reports every delivery as handled.
pub struct Silent;

impl NotificationStrategy for Silent {
    fn try_deliver(&self, _: &str, _: &HudNotice) -> Result<(), NotificationError> {
        Ok(())
    }
}
