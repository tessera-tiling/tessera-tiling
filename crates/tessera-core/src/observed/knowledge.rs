// SPDX-License-Identifier: GPL-3.0-or-later
//! Observed knowledge: a fact the platform reported versus a fact it did not.

use crate::layout::WindowId;

/// Why an observation carries no value.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Unobserved {
    /// The platform has no public read for this fact.
    Unsupported,
    /// The read failed, or the update did not carry the fact.
    Unread,
}

/// A fact the backend either reported or could not observe.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Observed<T> {
    Known(T),
    Unknown(Unobserved),
}

impl<T> Observed<T> {
    pub const fn known(&self) -> Option<&T> {
        match self {
            Self::Known(value) => Some(value),
            Self::Unknown(_) => None,
        }
    }
}

impl Observed<bool> {
    /// True only for a reported `true`.
    pub const fn is_known_true(self) -> bool {
        matches!(self, Self::Known(true))
    }

    /// True only for a reported `false`.
    pub const fn is_known_false(self) -> bool {
        matches!(self, Self::Known(false))
    }
}

/// What the platform reported about a window's transient parent.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ParentRelation {
    /// The platform confirmed the window has no parent.
    KnownNone,
    /// The platform reported the parent's identity.
    Parent(WindowId),
    /// The platform confirmed a parent relation without its identity.
    TransientWithoutIdentity,
    /// The relation was not observed.
    Unknown,
}

impl ParentRelation {
    /// True when a parent relation is known to exist, with or without identity.
    pub const fn is_transient(self) -> bool {
        matches!(self, Self::Parent(_) | Self::TransientWithoutIdentity)
    }

    /// The parent's identity, when the platform reported one.
    pub const fn parent(self) -> Option<WindowId> {
        match self {
            Self::Parent(id) => Some(id),
            Self::KnownNone | Self::TransientWithoutIdentity | Self::Unknown => None,
        }
    }
}
