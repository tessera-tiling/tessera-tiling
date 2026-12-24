// SPDX-License-Identifier: GPL-3.0-or-later
//! A save keeps the comments a person wrote inside a list, and each one at its own entry.

use std::fs;

use crate::support::TempConfig;
use tessera_config::persistence::{SaveRequest, save_with};
use tessera_config::{AppConfig, load_config, save_config};
use tessera_core::layout::LayoutId;

const RULES: &str = "\
# my file
floating:
  # the calculator
  - id: org.example.Calculator # calc
    future: 1 # not ours
  - org.example.Clock # small
  # the mail

  # only the inbox
  - id: org.example.Mail
    window-titles:
      # the first one
      - Inbox # in
      - Drafts
# after the rules
window-max-count: 8
";

/// The file after `change` was saved. It holds the rules and the layouts of the configuration, and
/// a save of what it holds writes nothing.
fn after(text: &str, change: impl FnOnce(&mut AppConfig)) -> String {
    let temp = TempConfig::with(text);
    let (mut config, _) = temp.load();
    change(&mut config);
    save_config(&temp.path, &config).unwrap();
    let after = fs::read_to_string(&temp.path).unwrap();
    let (read, _) = load_config(&temp.path).unwrap();
    assert_eq!(read.floating, config.floating, "{after}");
    assert_eq!(read.window_workspaces(), config.window_workspaces());
    assert_eq!(read.layouts, config.layouts);
    save_config(&temp.path, &read).unwrap();
    assert_eq!(fs::read_to_string(&temp.path).unwrap(), after);
    after
}

#[test]
fn a_rule_that_is_turned_off_and_on_keeps_its_comments() {
    let off = after(RULES, |config| config.floating[0].enabled = false);
    assert_eq!(
        off,
        RULES.replace(
            "future: 1 # not ours\n",
            "future: 1 # not ours\n    enabled: false\n"
        )
    );
    let on = after(&off, |config| config.floating[0].enabled = true);
    assert_eq!(on, RULES);
}

#[test]
fn a_rule_of_one_word_that_is_turned_off_keeps_every_comment() {
    let off = after(RULES, |config| config.floating[1].enabled = false);
    for comment in RULES.lines().filter_map(|line| line.split_once('#')) {
        assert!(off.contains(comment.1), "{:?} is lost: {off}", comment.1);
    }
}

#[test]
fn a_title_that_is_added_or_removed_keeps_the_comments_of_the_others() {
    let added = after(RULES, |config| {
        config.floating[2].window_titles.push("Sent".to_owned());
    });
    assert_eq!(
        added,
        RULES.replace("- Drafts\n", "- Drafts\n      - Sent\n")
    );
    let removed = after(RULES, |config| {
        config.floating[2].window_titles.pop();
    });
    assert_eq!(removed, RULES.replace("      - Drafts\n", ""));
}

#[test]
fn a_rule_moves_with_its_comments() {
    let moved = after(RULES, |config| config.floating.swap(0, 1));
    assert_eq!(
        moved,
        RULES
            .replace("  - org.example.Clock # small\n", "")
            .replace(
                "  # the calc",
                "  - org.example.Clock # small\n  # the calc"
            )
    );
}

#[test]
fn the_comments_of_the_neighbours_stay_when_a_rule_goes() {
    let gone = after(RULES, |config| {
        config.remove_floating_rule(1).unwrap();
    });
    assert_eq!(gone, RULES.replace("  - org.example.Clock # small\n", ""));
}

#[test]
fn the_comment_above_a_removed_rule_stays() {
    let gone = after(RULES, |config| {
        config.remove_floating_rule(2).unwrap();
    });
    for kept in [
        "  # the mail\n",
        "  # only the inbox\n",
        "# after the rules\n",
    ] {
        assert!(gone.contains(kept), "{kept:?} is lost: {gone}");
    }
}

/// The undo of a removed rule gives the list back as it was, each comment at its own rule.
#[test]
fn a_removed_rule_comes_back_with_its_comments() {
    for index in 0..3 {
        let temp = TempConfig::with(RULES);
        let (mut config, _) = temp.load();
        let removed = config.remove_floating_rule(index).unwrap();
        let gone = save_config(&temp.path, &config).unwrap();
        config.restore_floating_rule(removed);
        let request = SaveRequest::new(Some(&gone), &|_| Ok(())).floating_source(Some(RULES));
        assert_eq!(save_with(&temp.path, &config, &request).unwrap(), RULES);
    }
}

#[test]
fn the_comment_above_the_only_rule_stays_when_it_goes_and_comes_back() {
    let text = "floating:\n  # the clock\n  - org.example.Clock # small\nwindow-max-count: 8\n";
    let temp = TempConfig::with(text);
    let (mut config, _) = temp.load();
    let removed = config.remove_floating_rule(0).unwrap();
    let gone = save_config(&temp.path, &config).unwrap();
    assert!(gone.contains("# the clock"), "{gone}");
    config.restore_floating_rule(removed);
    let request = SaveRequest::new(Some(&gone), &|_| Ok(())).floating_source(Some(text));
    let back = save_with(&temp.path, &config, &request).unwrap();
    for comment in ["# the clock", "# small"] {
        assert_eq!(back.matches(comment).count(), 1, "{back}");
    }
}

#[test]
fn a_new_rule_leaves_the_comments_of_the_others() {
    let added = after(RULES, |config| {
        let mut rule = config.floating[1].clone();
        rule.bundle_id = "org.example.New".to_owned();
        config.floating.insert(1, rule);
    });
    assert_eq!(
        added,
        RULES.replace(
            "  - org.example.Clock",
            "  - org.example.New\n  - org.example.Clock"
        )
    );
}

#[test]
fn the_rules_of_the_areas_keep_their_comments() {
    let text = "\
workspace-assignments:
# the browser
- id: org.example.Browser # web
  window-titles: []
  workspace: 1
- id: org.example.Chat
  window-titles: []
  workspace: 2 # talk";
    let moved = after(text, |config| {
        let mut rules = config.window_workspaces();
        rules.swap(0, 1);
        rules[1].enabled = false;
        config.set_window_workspaces(&rules);
    });
    assert_eq!(
        moved,
        "\
workspace-assignments:
- id: org.example.Chat
  window-titles: []
  workspace: 2 # talk
# the browser
- id: org.example.Browser # web
  window-titles: []
  workspace: 1
  enabled: false
"
    );
}

#[test]
fn entries_that_end_with_any_letter_keep_their_comments() {
    let text = "\
floating:
  - id: org.example.Mail
    window-titles:
      # the inbox
      - Входящие
      - 收件箱 # in Chinese
      - Café
";
    let gone = after(text, |config| {
        config.floating[0].window_titles.pop();
    });
    assert_eq!(gone, text.replace("      - Café\n", ""));
    let moved = after(text, |config| config.floating[0].window_titles.swap(0, 1));
    assert_eq!(
        moved,
        text.replace("      - 收件箱 # in Chinese\n", "")
            .replace("      # the", "      - 收件箱 # in Chinese\n      # the")
    );
}

#[test]
fn a_text_block_moves_with_its_last_line() {
    let text = "\
floating:
  - id: org.example.Calculator
    note: |
      my text
      # not a comment
  # the clock
  - org.example.Clock
";
    let moved = after(text, |config| config.floating.swap(0, 1));
    assert_eq!(
        moved,
        "\
floating:
  # the clock
  - org.example.Clock
  - id: org.example.Calculator
    note: |
      my text
      # not a comment
"
    );
}

#[test]
fn a_rule_is_told_from_another_one_of_the_same_application() {
    let text = "\
floating:
  # the list
  - id: org.example.Mail
    window-titles: [Inbox]
  # the editor
  - id: org.example.Mail
    window-titles: [Compose]
";
    let changed = after(text, |config| {
        config.floating.remove(0);
        config.floating[0].enabled = false;
    });
    let kept = "  # the editor\n  - id: org.example.Mail\n    window-titles: [Compose]\n";
    assert!(changed.contains(kept), "{changed}");
}

#[test]
fn a_layout_moves_in_the_cycle_with_its_comment() {
    let text = "layouts:\r\n  - tall # mine\r\n  # for reading\r\n  - wide\r\n  - column\r\n";
    let moved = after(text, |config| {
        config.layouts = vec![LayoutId::Wide, LayoutId::Tall];
    });
    assert_eq!(
        moved,
        "layouts:\r\n  # for reading\r\n  - wide\r\n  - tall # mine\r\n"
    );
}

#[test]
fn a_list_on_one_line_is_written_as_before() {
    let text = "layouts: [tall, wide] # cycle\n";
    let moved = after(text, |config| config.layouts.reverse());
    assert!(moved.contains("# cycle"), "{moved}");
}

const BEFORE_UNDO: &str = "floating:
  - org.example.Clock # small
  - org.example.Mail # inbox
window-max-count: 8
";

fn undo_after(edit: impl FnOnce(&str) -> String) -> String {
    undo_from(BEFORE_UNDO, edit)
}

fn undo_from(before: &str, edit: impl FnOnce(&str) -> String) -> String {
    let temp = TempConfig::with(before);
    let (mut config, _) = temp.load();
    let removed = config.remove_floating_rule(1).unwrap();
    let gone = save_config(&temp.path, &config).unwrap();
    assert!(!gone.contains("org.example.Mail"), "{gone}");
    let current = edit(&gone);
    if current != gone {
        fs::write(&temp.path, &current).unwrap();
    }
    let (mut config, _) = temp.load();
    config.restore_floating_rule(removed);
    let request = SaveRequest::new(Some(&current), &|_| Ok(())).floating_source(Some(before));
    save_with(&temp.path, &config, &request).unwrap();
    assert_eq!(temp.load().0.floating, config.floating);
    fs::read_to_string(&temp.path).unwrap()
}

#[test]
fn rule_undo_restores_comments_on_an_untouched_list() {
    assert_eq!(undo_after(str::to_owned), BEFORE_UNDO);
}

#[test]
fn rule_undo_keeps_a_new_comment_on_another_rule() {
    let back = undo_after(|text| text.replace("# small", "# always visible"));
    assert!(
        back.contains("org.example.Clock # always visible"),
        "{back}"
    );
    assert!(!back.contains("# small"), "{back}");
}

#[test]
fn rule_undo_restores_comments_after_an_edit_outside_the_list() {
    let back = undo_after(|text| text.replace("window-max-count: 8", "window-max-count: 9"));
    assert_eq!(
        back,
        BEFORE_UNDO.replace("window-max-count: 8", "window-max-count: 9")
    );
}

#[test]
fn rule_undo_keeps_a_new_comment_on_a_one_line_list() {
    let before = "floating: [org.example.Clock, org.example.Mail] # small\n";
    let back = undo_from(before, |text| text.replace("# small", "# always visible"));
    assert_eq!(back.matches("# always visible").count(), 1, "{back}");
    assert!(!back.contains("# small"), "{back}");
}
