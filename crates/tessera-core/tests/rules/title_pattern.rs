// SPDX-License-Identifier: GPL-3.0-or-later
//! A title copied from a window becomes a rule pattern that matches that title.
//!
//! Title rules are unanchored regular expressions, so a title with `(`, `.` or
//! `+` in it would otherwise be an invalid or a looser pattern.

use crate::rules::seams::*;

use crate::rules::windows::window;

use tessera_core::geometry::Rect;
use tessera_core::model::WorkspaceId;
use tessera_core::observed::Window;
use tessera_core::rules::{
    RuleDestination, WindowRuleSet, WorkspaceRule, exact_title_pattern, literal_title_pattern,
    literal_title_text,
};

fn mail_window() -> Window {
    let mut w = window(1);
    w.observed.frame = Some(Rect::new(0, 0, 400, 300).unwrap());
    w.observed.identity.instance = "mail".into();
    w.observed.identity.class = "Thunderbird".into();
    w
}

/// Whether a rule built from `pattern` assigns a window titled `title`.
fn assigns(pattern: &str, title: &str) -> bool {
    let rules = WindowRuleSet {
        workspace_rules: vec![WorkspaceRule {
            enabled: true,
            id: "Thunderbird".into(),
            window_titles: vec![pattern.to_owned()],
            destination: RuleDestination::named(WorkspaceId::new(2)),
            scope: None,
        }],
        ..WindowRuleSet::default()
    };

    workspace_for(&mail_window(), &rules, Some(title)) == Some(WorkspaceId::new(2))
}

#[test]
fn a_literal_title_pattern_matches_the_title_it_came_from() {
    for title in [
        "Inbox - Mail",
        "Inbox (3) - Mail",
        "notes.txt [modified]",
        "a+b=c? {x} ^top$ | #1 & ~tilde \\ slash",
        "Inbox, 3 unread",
        "*scratch* \\* a, b",
        "plain",
    ] {
        let pattern = literal_title_pattern(title);
        assert!(
            assigns(&pattern, title),
            "{pattern:?} must match {title:?} through a rule"
        );
    }
}

#[test]
fn a_literal_title_pattern_does_not_match_a_look_alike() {
    assert!(!assigns(&literal_title_pattern("a.b"), "axb"));
    assert!(!assigns(
        &literal_title_pattern("Document (1)"),
        "Document 1"
    ));
    assert!(!assigns(&literal_title_pattern("a+"), "aaa"));
}

/// A comma becomes a hex escape of itself, never a wildcard: a title that is
/// a lone comma would otherwise match every titled window, and "A, B" would
/// match "A; B".
#[test]
fn a_comma_title_does_not_match_a_look_alike() {
    assert!(!assigns(&literal_title_pattern(","), "Inbox"));
    assert!(!assigns(&literal_title_pattern("A, B"), "A; B"));
    assert!(assigns(&literal_title_pattern("A, B"), "A, B"));
}

/// The match is unanchored: the pattern finds the title anywhere in a longer
/// one, so it contains the title literally rather than equalling it.
#[test]
fn a_literal_title_pattern_is_found_inside_a_longer_title() {
    assert!(assigns(&literal_title_pattern("Mail"), "Mail - Inbox"));
}

#[test]
fn a_comma_in_a_title_stays_inside_one_comma_separated_entry() {
    let title = "Inbox, 3 unread";
    let pattern = literal_title_pattern(title);

    assert!(
        !pattern.contains(','),
        "the editors split the field on commas: {pattern:?}"
    );
    assert!(
        assigns(&pattern, title),
        "{pattern:?} still matches {title:?}"
    );
    for title in [",", ",,", "a,b", "*,*"] {
        let pattern = literal_title_pattern(title);
        assert!(!pattern.contains(','), "{title:?} gave {pattern:?}");
    }
}

/// A `*` is written as a hex escape too: the configuration reports any title
/// pattern that contains `*` as a leftover glob, escaped or not.
#[test]
fn a_star_in_a_title_leaves_no_star_in_the_pattern() {
    for title in ["*", "*scratch*", "a\\*b"] {
        let pattern = literal_title_pattern(title);
        assert!(!pattern.contains('*'), "{title:?} gave {pattern:?}");
        assert!(assigns(&pattern, title), "{pattern:?} matches {title:?}");
    }
    assert!(!assigns(&literal_title_pattern("a*"), "aaa"));
}

#[test]
fn an_empty_title_gives_an_empty_pattern() {
    assert_eq!(literal_title_pattern(""), "");
}

#[test]
fn exact_matches_only_the_whole_title() {
    let pattern = exact_title_pattern("Notas (1)");
    assert!(assigns(&pattern, "Notas (1)"));
    assert!(!assigns(&pattern, "Minhas Notas (1)"));
    assert!(!assigns(&pattern, "Notas (1) - mais"));
}

#[test]
fn a_pattern_made_here_is_recognized_as_literal() {
    assert_eq!(
        literal_title_text(&literal_title_pattern("a.b*c,d")),
        Some(("a.b*c,d".to_owned(), false))
    );
    assert_eq!(
        literal_title_text(&exact_title_pattern("x")),
        Some(("x".to_owned(), true))
    );
    for title in [
        "",
        "$",
        "^",
        r"a\*b",
        "Document (1) [x] {y} #&-~|?+",
        "é, ü",
    ] {
        for exact in [false, true] {
            let pattern = if exact {
                exact_title_pattern(title)
            } else {
                literal_title_pattern(title)
            };
            assert_eq!(
                literal_title_text(&pattern),
                Some((title.to_owned(), exact)),
                "{pattern:?}"
            );
        }
    }
}

#[test]
fn an_existing_regex_is_not_recognized_as_literal() {
    for pattern in ["^Chrome.*$", "a|b", "a.b", r"\d+", r"a\", "a,b", "a*"] {
        assert_eq!(literal_title_text(pattern), None, "{pattern:?}");
    }
}
