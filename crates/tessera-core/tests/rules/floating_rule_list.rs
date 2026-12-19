// SPDX-License-Identifier: GPL-3.0-or-later
//! The application's own floating classes join a blacklist once, in order.

use tessera_core::rules::{APP_FLOATING_CLASSES, WindowRule, WindowRuleSet};

fn empty() -> WindowRuleSet {
    WindowRuleSet {
        floating_rules: Vec::new(),
        ..WindowRuleSet::default()
    }
}

#[test]
fn blacklist_gains_app_classes_in_order() {
    let mut set = empty();
    set.add_app_floating_classes();
    let ids: Vec<&str> = set.floating_rules.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, APP_FLOATING_CLASSES);
}

#[test]
fn existing_class_is_not_duplicated() {
    let mut set = empty();
    set.floating_rules.push(WindowRule::new("tessera"));
    set.add_app_floating_classes();
    assert_eq!(set.floating_rules.len(), APP_FLOATING_CLASSES.len());
}
