// SPDX-License-Identifier: GPL-3.0-or-later
//! Window rules: identity matching, float and unmanaged verdicts, workspace assignment, precedence and tie-breaks.
//!
//! One test binary; each submodule under `rules/` owns one subject.

#[path = "support/seams.rs"]
mod seams;

#[path = "support/windows.rs"]
mod windows;

#[path = "rules/application_identity_rules_contract.rs"]
mod application_identity_rules_contract;
#[path = "rules/class_pattern.rs"]
mod class_pattern;
#[path = "rules/cross_platform_identity_matching.rs"]
mod cross_platform_identity_matching;
#[path = "rules/deferred_floating_reconciliation.rs"]
mod deferred_floating_reconciliation;
#[path = "rules/disabled_rules.rs"]
mod disabled_rules;
#[path = "rules/floating_rule_list.rs"]
mod floating_rule_list;
#[path = "rules/floating_small_windows.rs"]
mod floating_small_windows;
#[path = "rules/identity_contract.rs"]
mod identity_contract;
#[path = "rules/identity_selector_and_window_rules_invariants.rs"]
mod identity_selector_and_window_rules_invariants;
#[path = "rules/inventory_eligibility.rs"]
mod inventory_eligibility;
#[path = "rules/maximized_window.rs"]
mod maximized_window;
#[path = "rules/scoped_workspace_rules.rs"]
mod scoped_workspace_rules;
#[path = "rules/snapshot_rule_matching.rs"]
mod snapshot_rule_matching;
#[path = "rules/title_pattern.rs"]
mod title_pattern;
#[path = "rules/title_rules.rs"]
mod title_rules;
#[path = "rules/window_evaluator.rs"]
mod window_evaluator;
#[path = "rules/window_inventory_truth_table.rs"]
mod window_inventory_truth_table;
#[path = "rules/window_rule_precedence_and_tiebreak_contract.rs"]
mod window_rule_precedence_and_tiebreak_contract;
#[path = "rules/window_verdicts.rs"]
mod window_verdicts;
