// SPDX-License-Identifier: Elastic-2.0
//! Session-only display data. Names are self-reported.

#[cfg(test)]
mod tests {
    use super::*;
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

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use tessera_core::mcp::activity::{Agent, AgentActivity};

#[derive(Default)]
struct State {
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
    s.chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect::<String>()
        .trim()
        .to_owned()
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
            self.log.update(|s| s.touch(name));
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
