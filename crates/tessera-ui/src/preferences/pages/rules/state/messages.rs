// SPDX-License-Identifier: GPL-3.0-or-later
//! Bind the rules and the current editor to the rows of this snapshot.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::preferences::pages) enum RuleAction {
    Enabled,
    Edit,
    Remove,
    Move(bool),
}
#[derive(Clone, Copy)]
pub(in crate::preferences::pages) enum Field {
    App,
    Title,
    Float,
    Main,
    Sticky,
    Fullscreen,
    Area,
    Match(RuleMatch),
    Apply,
    Destination,
    Monitor,
    Window,
}
#[derive(Clone, Copy)]
pub(in crate::preferences::pages) enum Message {
    New,
    Test,
    Default(bool),
    Small,
    Threshold,
    Undo,
    Verdict,
    Rule(usize, RuleAction),
    Close,
    Save,
    Pick,
    Field(Field),
}

impl RulesPageState {
    pub(crate) fn has_message(&self, node: &NodeId) -> bool {
        self.bindings.0.contains_key(node)
    }
}
