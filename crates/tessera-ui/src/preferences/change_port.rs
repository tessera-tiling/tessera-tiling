// SPDX-License-Identifier: GPL-3.0-or-later
//! How a window sends a change to the session and hears the answer later. A provider whose
//! session runs in the same thread answers at once; one whose session runs elsewhere answers
//! when the reply arrives. How long the window waits, and what silence means, is decided here.

use std::time::Duration;

use tessera_i18n::Localizer;

use super::{ChangeFailure, PreferencesChange};

/// How long the window waits for the session to answer a change before it reports
/// [`ChangeFailure::NoAnswer`].
pub const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);

/// Hears the answer of the session to one change.
pub type Reply = Box<dyn FnOnce(Result<(), ChangeFailure>)>;

/// The window's line to the session.
pub trait ChangePort {
    /// Sends `change`; `reply` hears the answer, now or later, at most once.
    fn submit(&self, change: PreferencesChange, reply: Reply);
}

/// A session in the same thread answers at once.
impl<F: Fn(PreferencesChange) -> Result<(), ChangeFailure>> ChangePort for F {
    fn submit(&self, change: PreferencesChange, reply: Reply) {
        reply(self(change));
    }
}

impl ChangeFailure {
    /// The failure of a change the session did not answer within [`ANSWER_TIMEOUT`].
    #[must_use]
    pub fn no_answer(localizer: &Localizer) -> Self {
        Self::NoAnswer(localizer.text(tessera_i18n::ids::UI_CHANGE_NO_ANSWER))
    }
}
