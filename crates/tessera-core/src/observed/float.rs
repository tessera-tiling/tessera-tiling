// SPDX-License-Identifier: GPL-3.0-or-later
//! Why a window floats: the choice of the user, the verdict of the rules and the automatic
//! float for lack of space, which outlive each other and so stay apart.

use super::{Window, WindowModel};
use crate::overflow::LearnedMinimum;
use crate::rules::FloatReason;

/// The float Tessera gave a window because no layout had room for it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct OverflowFloat {
    /// The slot the window manager refused before; zero when the minimum sizes explain the
    /// float.
    pub refused: LearnedMinimum,
}

/// What makes a window float, by precedence: the user, then a rule, then lack of space.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FloatCause {
    User,
    Rule(FloatReason),
    Overflow(OverflowFloat),
}

impl WindowModel {
    /// The choice of the user: floated, forced tiled (`false`), or none.
    pub const fn user_float(&self) -> Option<bool> {
        self.user_float
    }

    /// Records the choice of the user, which ends an automatic float.
    pub const fn set_user_float(&mut self, floating: bool) {
        self.user_float = Some(floating);
        self.overflow_float = None;
    }

    /// Records the verdict of the rules.
    pub const fn set_rule_float(&mut self, reason: FloatReason) {
        self.rule_float = reason;
    }

    /// Starts or ends the automatic float. Returns whether the model took the value: the
    /// choice of the user stands, so such a window never floats for lack of space.
    pub const fn set_overflow_float(&mut self, float: Option<OverflowFloat>) -> bool {
        let accepted = float.is_none() || self.user_float.is_none();
        if accepted {
            self.overflow_float = float;
        }
        accepted
    }

    /// The automatic float, also while a rule floats the window too.
    pub(crate) const fn overflow_float(&self) -> Option<OverflowFloat> {
        self.overflow_float
    }

    /// Keeps what the session knew of the window when an observation rebuilds it.
    pub fn carry_over(&mut self, previous: &Self) {
        self.user_float = previous.user_float.or(self.user_float);
        self.overflow_float = previous.overflow_float;
        if previous.deferred_rules.is_some() {
            self.deferred_rules.clone_from(&previous.deferred_rules);
        }
        self.initial = previous.initial.or(self.initial);
        self.learned_minimum = previous.learned_minimum.or(self.learned_minimum);
        self.declared_minimum = self.declared_minimum.or(previous.declared_minimum);
        self.learned_maximum = previous.learned_maximum.or(self.learned_maximum);
        self.declared_maximum = self.declared_maximum.or(previous.declared_maximum);
        self.limit_measurement = previous.limit_measurement;
        self.ceiling_witness = previous.ceiling_witness;
        self.floor_witness = previous.floor_witness;
    }
}

impl Window {
    /// Why the window floats; `None` when it does not.
    pub const fn float_cause(&self) -> Option<FloatCause> {
        match self.model.user_float {
            Some(true) => return Some(FloatCause::User),
            Some(false) => return None,
            None => {}
        }
        if self.model.rule_float.floats() {
            return Some(FloatCause::Rule(self.model.rule_float));
        }
        match self.model.overflow_float {
            Some(float) => Some(FloatCause::Overflow(float)),
            None => None,
        }
    }

    pub const fn is_floating(&self) -> bool {
        self.float_cause().is_some()
    }

    /// Whether the window floats only because no layout had room for it, so Tessera may tile it
    /// again: neither the user nor a rule wants it to float.
    pub const fn waits_for_space(&self) -> bool {
        matches!(self.float_cause(), Some(FloatCause::Overflow(_)))
    }
}
