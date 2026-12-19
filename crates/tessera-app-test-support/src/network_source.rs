// SPDX-License-Identifier: GPL-3.0-or-later
//! A settable network source for profile tests.

use std::sync::Mutex;

use tessera_core::profiles::{Fact, NetworkFacts, NetworkSource, UnknownReason};

/// Reports the primary connection a test sets; starts `Unknown(NotYetObserved)`.
pub struct FakeNetworkSource(Mutex<Fact<NetworkFacts>>);

impl Default for FakeNetworkSource {
    fn default() -> Self {
        Self(Mutex::new(Fact::Unknown(UnknownReason::NotYetObserved)))
    }
}

impl FakeNetworkSource {
    /// Changes the connection, as a platform notification would.
    pub fn set(&self, facts: Fact<NetworkFacts>) {
        *self.0.lock().unwrap() = facts;
    }
}

impl NetworkSource for FakeNetworkSource {
    fn current(&self) -> Fact<NetworkFacts> {
        self.0.lock().unwrap().clone()
    }
}
