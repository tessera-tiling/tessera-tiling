// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe changes to the identity of a window system.
use crate::events::SessionInvalidation;

/// Edge detector over an identity the platform keeps while the same window system runs.
///
/// The first identity seen is the baseline; a different one later is a restart.
#[derive(Clone, Debug)]
pub struct IdentityWatch<T> {
    seen: Option<T>,
}

impl<T: PartialEq> IdentityWatch<T> {
    #[must_use]
    pub const fn new() -> Self {
        Self { seen: None }
    }

    /// Records `identity`; `Some(SessionRestarted)` when it differs from the one before.
    pub fn observe(&mut self, identity: T) -> Option<SessionInvalidation> {
        let restarted = self.seen.as_ref().is_some_and(|seen| *seen != identity);
        self.seen = Some(identity);
        restarted.then_some(SessionInvalidation::SessionRestarted)
    }
}

impl<T: PartialEq> Default for IdentityWatch<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_identity_is_a_restart_and_the_first_one_is_not() {
        let mut watch = IdentityWatch::new();
        assert_eq!(watch.observe(0x40_u64), None);
        assert_eq!(watch.observe(0x40), None);
        assert_eq!(
            watch.observe(0x52),
            Some(SessionInvalidation::SessionRestarted)
        );
        assert_eq!(watch.observe(0x52), None);
    }
}
