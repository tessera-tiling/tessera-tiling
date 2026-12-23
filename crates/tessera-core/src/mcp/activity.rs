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
    pub agents: Vec<Agent>,
    pub joins: u64,
    pub latest: String,
}
