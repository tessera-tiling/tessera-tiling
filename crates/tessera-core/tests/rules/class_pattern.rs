// SPDX-License-Identifier: GPL-3.0-or-later
//! A class copied from a window becomes an application-id pattern that
//! matches that class.
//!
//! Application ids are matched as globs (`glob-match`: `*`, `?`, `[…]`, `{…}`,
//! a leading `!`, and `\` to escape), so a class with one of those characters
//! in it would otherwise be a wider pattern or an invalid one.

use crate::rules::windows::window_on;

use crate::rules::seams::*;

use tessera_core::geometry::Rect;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::rules::{RuleDestination, WindowRuleSet, WorkspaceRule, literal_class_pattern};

fn classed_window(class: &str) -> Window {
    let mut w = window_on(1, OutputId::new(0), WorkspaceId::new(0));
    w.observed.frame = Some(Rect::new(0, 0, 400, 300).unwrap());
    w.observed.identity.class = class.into();
    w.observed.client = Rect::new(0, 0, 400, 300);
    w
}

/// Whether a rule whose application id is `pattern` claims a window of
/// `class`.
fn claims(pattern: &str, class: &str) -> bool {
    let rules = WindowRuleSet {
        workspace_rules: vec![WorkspaceRule {
            enabled: true,
            id: pattern.to_owned(),
            window_titles: Vec::new(),
            destination: RuleDestination::named(WorkspaceId::new(2)),
            scope: None,
        }],
        ..WindowRuleSet::default()
    };

    workspace_for(&classed_window(class), &rules, None) == Some(WorkspaceId::new(2))
}

#[test]
fn a_literal_class_pattern_matches_the_class_it_came_from() {
    for class in [
        "Weird*App[1]",
        "a?b",
        "{x,y}",
        r"back\slash",
        "!negated",
        "C++ [beta]",
        "dir/app",
        "Comma,Class",
        "Plain",
    ] {
        let pattern = literal_class_pattern(class);
        assert!(claims(&pattern, class), "{pattern:?} must claim {class:?}");
    }
}

#[test]
fn a_literal_class_pattern_does_not_match_a_look_alike() {
    let pattern = literal_class_pattern("Weird*App[1]");
    assert_eq!(pattern, r"Weird\*App\[1\]");
    for look_alike in ["WeirdXApp1", "WeirdXYZApp[1]", "WeirdApp1", "Weird*App1"] {
        assert!(
            !claims(&pattern, look_alike),
            "{pattern:?} claimed {look_alike:?}"
        );
    }
    assert!(!claims(&literal_class_pattern("a?b"), "axb"));
    assert!(!claims(&literal_class_pattern("{x,y}"), "x"));
    assert!(!claims(&literal_class_pattern("!negated"), "Other"));
    // Application ids match without regard to case, as before.
    assert!(claims(&pattern, "weird*app[1]"));
}

#[test]
fn a_class_without_glob_characters_is_written_as_it_is() {
    assert_eq!(literal_class_pattern("Mousepad"), "Mousepad");
    assert_eq!(
        literal_class_pattern("org.gnome.Nautilus"),
        "org.gnome.Nautilus"
    );
}
