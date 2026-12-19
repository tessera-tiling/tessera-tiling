// SPDX-License-Identifier: GPL-3.0-or-later
//! The window facts an adapter observes: its promise about which [`WindowState`] facts are
//! ever `Known`.

use tessera_core::observed::{Observed, Unobserved};

use crate::facets::WindowState;

/// One fact of a [`WindowState`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, strum::VariantArray)]
pub enum WindowFact {
    Iconic,
    Fullscreen,
    Maximized,
    Modal,
    Sticky,
    OffSpace,
    FixedSize,
}

impl WindowFact {
    /// This fact as `state` reports it.
    #[must_use]
    pub const fn read(self, state: &WindowState) -> Observed<bool> {
        match self {
            Self::Iconic => state.iconic,
            Self::Fullscreen => state.fullscreen,
            Self::Maximized => state.maximized,
            Self::Modal => state.modal,
            Self::Sticky => state.sticky,
            Self::OffSpace => state.off_space,
            Self::FixedSize => state.fixed_size,
        }
    }

    const fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

/// The window facts an adapter can observe. A fact outside the set is always reported
/// `Unknown(Unsupported)`, so a consumer tells an unsupported fact from an unread one without
/// inspecting each value.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct WindowFactSet(u8);

impl WindowFactSet {
    /// No fact.
    #[must_use]
    pub const fn empty() -> Self {
        Self(0)
    }

    /// Every fact: no promise that any of them is unsupported.
    #[must_use]
    pub const fn all() -> Self {
        Self::from_slice(<WindowFact as strum::VariantArray>::VARIANTS)
    }

    /// Builds a set from a slice of facts.
    #[must_use]
    pub const fn from_slice(facts: &[WindowFact]) -> Self {
        let mut set = Self::empty();
        let mut index = 0;
        while index < facts.len() {
            set = set.with(facts[index]);
            index += 1;
        }
        set
    }

    /// Adds a fact.
    #[must_use]
    pub const fn with(self, fact: WindowFact) -> Self {
        Self(self.0 | fact.bit())
    }

    /// Whether the fact is in the set.
    #[must_use]
    pub const fn contains(self, fact: WindowFact) -> bool {
        self.0 & fact.bit() != 0
    }

    /// Facts present, in declaration order.
    pub fn iter(self) -> impl Iterator<Item = WindowFact> {
        <WindowFact as strum::VariantArray>::VARIANTS
            .iter()
            .copied()
            .filter(move |fact| self.contains(*fact))
    }

    /// The facts outside the set that `state` reports as anything but `Unknown(Unsupported)`.
    #[must_use]
    pub fn violations(self, state: &WindowState) -> Vec<WindowFact> {
        <WindowFact as strum::VariantArray>::VARIANTS
            .iter()
            .copied()
            .filter(|fact| {
                !self.contains(*fact)
                    && fact.read(state) != Observed::Unknown(Unobserved::Unsupported)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facets::WindowFacts;

    #[test]
    fn a_fact_outside_the_set_must_read_unsupported() {
        let unsupported = Observed::Unknown(Unobserved::Unsupported);
        let state = WindowState::observed(WindowFacts {
            iconic: Observed::Known(false),
            fullscreen: Observed::Unknown(Unobserved::Unread),
            maximized: unsupported,
            modal: unsupported,
            sticky: Observed::Known(true),
            off_space: unsupported,
            fixed_size: unsupported,
        });
        let observed = WindowFactSet::from_slice(&[WindowFact::Iconic]);
        assert_eq!(
            observed.violations(&state),
            [WindowFact::Fullscreen, WindowFact::Sticky]
        );
        let all = observed
            .with(WindowFact::Fullscreen)
            .with(WindowFact::Sticky);
        assert!(all.violations(&state).is_empty());
        assert_eq!(
            all.iter().collect::<Vec<_>>(),
            [
                WindowFact::Iconic,
                WindowFact::Fullscreen,
                WindowFact::Sticky
            ]
        );
    }
}
