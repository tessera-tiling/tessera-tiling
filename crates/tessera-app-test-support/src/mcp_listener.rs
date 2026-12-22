// SPDX-License-Identifier: GPL-3.0-or-later
//! A state-based double of the MCP listener port: it records the calls the
//! loop makes, in order, and tells the session one fixed listener state.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_app::McpListenerPort;
use tessera_app::control::PendingOps;
use tessera_app::wiring::App;
use tessera_i18n::Localizer;
use tessera_ui::hud::HudNotice;
use tessera_ui::preferences::McpListenerState;

/// A listener that observes `state` on every follow. Clones share one call log.
#[derive(Clone)]
pub struct FakeMcpListener {
    state: McpListenerState,
    calls: Rc<RefCell<Vec<&'static str>>>,
}

impl FakeMcpListener {
    /// A listener the session sees as `state`.
    pub fn observing(state: McpListenerState) -> Self {
        Self {
            state,
            calls: Rc::default(),
        }
    }

    /// The calls made so far on this listener and its clones.
    pub fn calls(&self) -> Vec<&'static str> {
        self.calls.borrow().clone()
    }
}

impl McpListenerPort for FakeMcpListener {
    fn follow(
        &mut self,
        session: &RefCell<App>,
        _pending: &RefCell<PendingOps>,
        _localizer: &Localizer,
        _feedback: &mut Vec<HudNotice>,
    ) {
        self.calls.borrow_mut().push("follow");
        session.borrow_mut().set_mcp_listener(self.state, None);
    }

    fn run_jobs(&self, _session: &RefCell<App>, _pending: &RefCell<PendingOps>) {
        self.calls.borrow_mut().push("run_jobs");
    }

    fn notify_changes(&mut self, _session: &RefCell<App>) {
        self.calls.borrow_mut().push("notify_changes");
    }
}
