// SPDX-License-Identifier: GPL-3.0-or-later
//! What changed in the session under an open Preferences window, and what the window does about
//! it.
//!
//! The composition root records facts; the rule below decides whether the open window is rebuilt
//! or only reads the session again. Every provider receives the answer as one of the two existing
//! actions, so the rule is the same in every library.

/// One kind of change in the session an open Preferences window may show.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionChange {
    /// A startup fault changed or was corrected.
    Configuration,
    /// A monitor was plugged in or out or renamed: the monitor lists and the monitor move
    /// offer are stale.
    Outputs,
    /// A window opened or closed on its own: the "Areas and windows" page lists them.
    Windows,
    /// A value was set outside the window (the shortcut's toggle).
    Values,
    /// A monitor changed its size or place, as after a resolution change: the "Areas and
    /// windows" cards show each monitor's size.
    Geometry,
}

impl SessionChange {
    const ALL: [Self; 5] = [
        Self::Configuration,
        Self::Outputs,
        Self::Windows,
        Self::Values,
        Self::Geometry,
    ];

    /// What the open window does about this change alone.
    const fn refresh(self) -> PreferencesRefresh {
        match self {
            Self::Configuration | Self::Outputs => PreferencesRefresh::Rebuild,
            Self::Windows | Self::Values | Self::Geometry => PreferencesRefresh::Reread,
        }
    }

    const fn bit(self) -> u8 {
        match self {
            Self::Outputs => 1,
            Self::Windows => 1 << 1,
            Self::Values => 1 << 2,
            Self::Geometry => 1 << 3,
            Self::Configuration => 1 << 4,
        }
    }
}

/// The changes recorded since the window last asked; each kind counts once.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SessionChanges(u8);

impl SessionChanges {
    /// Records `change`.
    pub fn insert(&mut self, change: SessionChange) {
        self.0 |= change.bit();
    }

    /// Whether `change` was recorded.
    pub fn contains(self, change: SessionChange) -> bool {
        self.0 & change.bit() != 0
    }

    /// Whether nothing was recorded.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The changes recorded so far; the set is empty afterwards.
    pub fn take(&mut self) -> Self {
        std::mem::take(self)
    }
}

impl FromIterator<SessionChange> for SessionChanges {
    fn from_iter<I: IntoIterator<Item = SessionChange>>(changes: I) -> Self {
        let mut set = Self::default();
        changes.into_iter().for_each(|change| set.insert(change));
        set
    }
}

/// What an open Preferences window does after the session changed under it, from least to
/// most work.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum PreferencesRefresh {
    /// Nothing changed that the window shows.
    None,
    /// The window's parts read the session again; nothing is rebuilt, so drafts and focus stay.
    Reread,
    /// The window is rebuilt from a fresh snapshot, on its page.
    Rebuild,
}

/// The refresh `changes` needs. A structural change wins: the rebuilt window reads the fresh
/// session, so it answers a value change recorded in the same tick too.
pub fn preferences_refresh(changes: SessionChanges) -> PreferencesRefresh {
    SessionChange::ALL
        .into_iter()
        .filter(|change| changes.contains(*change))
        .map(SessionChange::refresh)
        .max()
        .unwrap_or(PreferencesRefresh::None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui_test_support::assert_eq;

    #[rstest::rstest]
    #[case::nothing(&[], PreferencesRefresh::None)]
    #[case::outputs(&[SessionChange::Outputs], PreferencesRefresh::Rebuild)]
    #[case::windows(&[SessionChange::Windows], PreferencesRefresh::Reread)]
    #[case::values(&[SessionChange::Values], PreferencesRefresh::Reread)]
    #[case::geometry(&[SessionChange::Geometry], PreferencesRefresh::Reread)]
    #[case::outputs_and_geometry(
        &[SessionChange::Geometry, SessionChange::Outputs],
        PreferencesRefresh::Rebuild
    )]
    #[case::windows_and_values(
        &[SessionChange::Windows, SessionChange::Values],
        PreferencesRefresh::Reread
    )]
    #[case::outputs_and_windows(
        &[SessionChange::Outputs, SessionChange::Windows],
        PreferencesRefresh::Rebuild
    )]
    #[case::outputs_and_values(
        &[SessionChange::Values, SessionChange::Outputs],
        PreferencesRefresh::Rebuild
    )]
    #[case::all(
        &[SessionChange::Windows, SessionChange::Values, SessionChange::Outputs],
        PreferencesRefresh::Rebuild
    )]
    fn preferences_refresh_follows_the_changes(
        #[case] changes: &[SessionChange],
        #[case] expected: PreferencesRefresh,
    ) {
        assert_eq!(
            preferences_refresh(changes.iter().copied().collect()),
            expected
        );
    }

    #[test]
    fn preferences_refresh_set_counts_each_change_once_and_take_empties_it() {
        let mut changes = SessionChanges::default();
        changes.insert(SessionChange::Windows);
        changes.insert(SessionChange::Windows);

        let taken = changes.take();

        assert_eq!(
            taken,
            [SessionChange::Windows]
                .into_iter()
                .collect::<SessionChanges>()
        );
        assert!(changes.is_empty());
    }
}
