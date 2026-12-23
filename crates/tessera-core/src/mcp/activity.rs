// SPDX-License-Identifier: GPL-3.0-or-later
//! In-memory facts for the preferences view.
use std::time::Instant;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Agent {
    pub name: String,
    pub connected: bool,
    pub seen: Instant,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AgentActivity {
    pub actions: Vec<Action>,
    pub agents: Vec<Agent>,
    pub joins: u64,
    pub latest: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionResult {
    Done,
    NoChange,
    Refused,
    Unconfirmed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Action {
    pub number: u64,
    pub agent: String,
    pub permission: &'static str,
    pub result: ActionResult,
    pub at: Instant,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AgentUndo {
    #[default]
    Empty,
    Ready(Option<u64>),
    Undone(Option<u64>),
}
