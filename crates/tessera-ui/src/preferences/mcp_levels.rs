// SPDX-License-Identifier: GPL-3.0-or-later
//! Compute an effective policy without storing a second representation of it.
use super::McpToolSelection;
use std::collections::BTreeSet;
use tessera_settings::McpMode;

#[test]
fn mcp_levels() {
    let actions = [
        ("read", "windows", false),
        ("focus", "windows", true),
        ("swap", "windows", true),
        ("layout", "layouts", false),
        ("batch", "batch", true),
    ];
    let mut p = Permissions::new(
        &actions,
        McpMode::ReadOnly,
        &McpToolSelection::Selected(vec!["read".into(), "old".into()]),
    );
    let mut removed = BTreeSet::new();
    assert!(!p.level_change("windows", 0, &removed));
    assert!(p.level_change("windows", 2, &removed));
    assert!(p.allows("batch"));
    assert!(p.toggle("focus", &mut removed));
    assert!(p.level_change("windows", 1, &removed));
    assert!(!p.allows("batch"));
    assert!(p.level_change("windows", 2, &removed));
    assert!(!p.allows("focus"));
    assert_eq!(
        p.saved(),
        (
            McpMode::Control,
            vec!["batch".into(), "old".into(), "read".into(), "swap".into()]
        )
    );
    assert!(p.toggle("swap", &mut removed));
    assert_eq!(p.level("windows"), 1);
    assert!(p.level_change("windows", 2, &removed));
    assert!(p.allows("focus") && p.allows("swap"));
    let mut all = Permissions::new(&actions, McpMode::ReadOnly, &McpToolSelection::All);
    assert_eq!(all.saved(), (McpMode::ReadOnly, vec![]));
    assert!(all.level_change("windows", 2, &BTreeSet::new()));
    assert_eq!(all.saved(), (McpMode::Control, vec![]));
}

/// Name, subject and whether this action changes the desktop.
pub type Action<'a> = (&'a str, &'a str, bool);
pub struct Permissions<'a> {
    actions: &'a [Action<'a>],
    allowed: BTreeSet<String>,
}
impl<'a> Permissions<'a> {
    pub fn new(actions: &'a [Action<'a>], mode: McpMode, selection: &McpToolSelection) -> Self {
        let allowed = match selection {
            McpToolSelection::All => actions
                .iter()
                .filter(|a| !a.2 || mode == McpMode::Control)
                .map(|a| a.0.to_owned())
                .collect(),
            McpToolSelection::Selected(names) => names
                .iter()
                .filter(|n| {
                    mode == McpMode::Control || !actions.iter().any(|a| a.0 == n.as_str() && a.2)
                })
                .cloned()
                .collect(),
        };
        Self { actions, allowed }
    }
    pub fn allows(&self, name: &str) -> bool {
        self.allowed.contains(name)
    }
    pub fn level(&self, subject: &str) -> usize {
        self.actions
            .iter()
            .filter(|a| a.1 == subject && self.allows(a.0))
            .map(|a| 1 + usize::from(a.2))
            .max()
            .unwrap_or(0)
    }
    pub fn control(&self) -> bool {
        self.actions
            .iter()
            .any(|a| a.1 != "batch" && a.2 && self.allows(a.0))
    }
    fn replace(&mut self, mut next: BTreeSet<String>, removed: &BTreeSet<String>) -> bool {
        if !self
            .actions
            .iter()
            .any(|a| a.1 != "batch" && next.contains(a.0))
        {
            return false;
        }
        let changes = self
            .actions
            .iter()
            .any(|a| a.1 != "batch" && a.2 && next.contains(a.0));
        for &(name, _, _) in self.actions.iter().filter(|a| a.1 == "batch") {
            if !changes {
                next.remove(name);
            } else if !self.control() && !removed.contains(name) {
                next.insert(name.to_owned());
            }
        }
        self.allowed = next;
        true
    }
    pub fn level_change(
        &mut self,
        subject: &str,
        level: usize,
        removed: &BTreeSet<String>,
    ) -> bool {
        if self.level(subject) == level {
            return true;
        }
        let mut next = self.allowed.clone();
        let restore = level > 0
            && self
                .actions
                .iter()
                .filter(|a| a.1 == subject && usize::from(a.2) + 1 == level)
                .all(|a| removed.contains(a.0));
        for &(name, _, write) in self.actions.iter().filter(|a| a.1 == subject) {
            if level > usize::from(write)
                && (!removed.contains(name) || restore && level == usize::from(write) + 1)
            {
                next.insert(name.to_owned());
            } else {
                next.remove(name);
            }
        }
        self.replace(next, removed)
    }
    pub fn toggle(&mut self, name: &str, removed: &mut BTreeSet<String>) -> bool {
        let mut next = self.allowed.clone();
        let off = next.remove(name);
        if !off {
            next.insert(name.to_owned());
        }
        if !self.replace(next, removed) {
            return false;
        }
        if off {
            removed.insert(name.to_owned());
        } else {
            removed.remove(name);
        }
        true
    }
    pub fn saved(&self) -> (McpMode, Vec<String>) {
        let control = self.control();
        let all = self
            .actions
            .iter()
            .filter(|a| control || !a.2)
            .map(|a| a.0.to_owned())
            .collect::<BTreeSet<_>>();
        (
            if control {
                McpMode::Control
            } else {
                McpMode::ReadOnly
            },
            if self.allowed == all {
                vec![]
            } else {
                self.allowed.iter().cloned().collect()
            },
        )
    }
}
