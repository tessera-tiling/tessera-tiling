// SPDX-License-Identifier: Elastic-2.0
//! Session-only display data. Names are self-reported.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use tessera_core::mcp::activity::{Agent, AgentActivity};

#[derive(Default)]
struct State {
    next: u64,
    view: AgentActivity,
    // Active sockets are bounded by the listener, including peers outside the four rows.
    active: std::collections::HashMap<String, usize>,
}
#[derive(Clone, Default)]
pub struct AgentLog {
    state: Arc<Mutex<State>>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}
impl AgentLog {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            wake: Some(Arc::new(wake)),
            ..Self::default()
        }
    }
    pub fn snapshot(&self) -> AgentActivity {
        self.lock().view.clone()
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn update(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.lock());
        if let Some(wake) = &self.wake {
            wake();
        }
    }
    pub fn connection(&self) -> Connection {
        Connection {
            log: self.clone(),
            name: OnceLock::new(),
        }
    }
}
pub struct Connection {
    log: AgentLog,
    name: OnceLock<String>,
}
fn clean(s: &str) -> String {
    use tessera_core::text::sanitize_text;
    let name = sanitize_text(s, 64);
    if name.chars().count() > 64 {
        sanitize_text(s, 63).trim().to_owned()
    } else {
        name.trim().to_owned()
    }
}
impl Connection {
    pub(crate) fn join(&self, title: &str, id: &str) {
        self.name.get_or_init(|| {
            let mut name = clean(title);
            if name.is_empty() {
                name = clean(id);
            }
            self.log.update(|s| {
                *s.active.entry(name.clone()).or_default() += 1;
                s.view.joins += 1;
                s.view.latest.clone_from(&name);
                s.touch(&name);
            });
            name
        });
    }
    pub(crate) fn touch(&self) {
        if let Some(name) = self.name.get() {
            self.log.lock().touch(name);
        }
    }
}
impl State {
    fn touch(&mut self, name: &str) {
        let agents = &mut self.view.agents;
        agents.retain(|a| a.name != name);
        agents.insert(
            0,
            Agent {
                name: name.to_owned(),
                connected: true,
                seen: Instant::now(),
            },
        );
        agents.truncate(4);
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        if let Some(name) = self.name.get() {
            self.log.update(|s| {
                if let Some(n) = s.active.get_mut(name) {
                    *n -= 1;
                    if *n == 0 {
                        s.active.remove(name);
                        if let Some(a) = s.view.agents.iter_mut().find(|a| a.name == *name) {
                            a.connected = false;
                        }
                        s.view
                            .agents
                            .sort_by_key(|a| (!a.connected, std::cmp::Reverse(a.seen)));
                    }
                }
            });
        }
    }
}

use tessera_core::mcp::activity::{Action, ActionResult};
impl Connection {
    pub(crate) fn number(&self) -> u64 {
        let mut s = self.log.lock();
        s.next += 1;
        s.next
    }
    pub(crate) fn record(&self, number: u64, permission: &'static str, outcome: &str) {
        let result = match outcome {
            "ok" | "confirmed" => ActionResult::Done,
            "no_change" => ActionResult::NoChange,
            "unconfirmed" => ActionResult::Unconfirmed,
            _ => ActionResult::Refused,
        };
        self.log.update(|s| {
            s.view.actions.insert(
                0,
                Action {
                    number,
                    agent: self.name.get().cloned().unwrap_or_default(),
                    permission,
                    result,
                    at: Instant::now(),
                },
            );
            s.view.actions.truncate(50);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn agent_log_reads_do_not_wake_every_window() {
        let log = AgentLog::new(|| panic!("unexpected wake"));
        let c = log.connection();
        c.name.set("reader".into()).unwrap();
        c.touch();
        assert_eq!(log.snapshot().agents[0].name, "reader");
        // No active registration for this isolated read.
        let mut c = c;
        c.name.take();
    }
    #[test]
    fn agents_display_safe_names() {
        assert_eq!(clean(" A\n\u{202e}B\u{2028}\u{200b}C "), "ABC");
        assert_eq!(clean(&"a".repeat(64)), "a".repeat(64));
        let prefix = "x".repeat(62);
        assert_eq!(clean(&format!("{prefix}e\u{301}abc")), format!("{prefix}…"));
    }
    #[test]
    fn agents_keep_only_fifty_known_calls() {
        let log = AgentLog::default();
        let peer = log.connection();
        peer.join("A", "");
        for _ in 0..51 {
            peer.record(peer.number(), "list_windows", "rejected");
        }
        let view = log.snapshot();
        assert_eq!(view.actions.len(), 50);
        let Action {
            number,
            agent,
            permission,
            result,
            at: _,
        } = &view.actions[0];
        assert_eq!(
            (*number, agent.as_str(), *permission, *result),
            (51, "A", "list_windows", ActionResult::Refused)
        );
        assert_eq!(view.actions[49].number, 2);
    }
    #[test]
    fn agents_unnamed_and_all_results() {
        let log = AgentLog::default();
        let c = log.connection();
        c.join("\n", "");
        assert_eq!(log.snapshot().agents[0].name, "");
        for (label, expected) in [
            ("ok", ActionResult::Done),
            ("confirmed", ActionResult::Done),
            ("no_change", ActionResult::NoChange),
            ("unconfirmed", ActionResult::Unconfirmed),
            ("rate_limited", ActionResult::Refused),
        ] {
            c.record(c.number(), "list_windows", label);
            assert_eq!(log.snapshot().actions[0].result, expected);
        }
    }
    #[test]
    fn agents_reconnect_and_share_a_name() {
        let log = AgentLog::default();
        let a = log.connection();
        let b = log.connection();
        a.join("A\n", "other");
        b.join("", "A");
        drop(a);
        assert_eq!(log.snapshot().agents.len(), 1);
        assert!(log.snapshot().agents[0].connected);
        drop(b);
        assert!(!log.snapshot().agents[0].connected);
        let c = log.connection();
        c.join("", "A");
        for i in 0..6 {
            log.connection().join("", &i.to_string());
        }
        let view = log.snapshot();
        assert_eq!(view.agents.len(), 4);
        assert_eq!(view.agents[0].name, "A");
        assert_eq!(clean(&"界".repeat(80)).chars().count(), 64);
    }
}
