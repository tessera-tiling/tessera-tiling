// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared test helpers for `tessera-i18n` tests.
// Each test binary includes this module and uses only part of it.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::{ast, parser};

#[allow(unused_imports)]
pub use tessera_i18n::manifest::message_ids;

pub type VariablesById = BTreeMap<String, BTreeSet<String>>;

/// Fluent variables referenced by every message value (`id`) and attribute (`id.attr`).
pub fn variables_by_id(source: &str) -> VariablesById {
    let resource = parser::parse(source).expect("valid Fluent catalog");
    resource
        .body
        .iter()
        .filter_map(|entry| match entry {
            ast::Entry::Message(message) => Some(message),
            _ => None,
        })
        .flat_map(|message| {
            let id = message.id.name;
            let mut entries = Vec::with_capacity(1 + message.attributes.len());
            if let Some(value) = &message.value {
                let mut names = BTreeSet::new();
                pattern_variables(value, &mut names);
                entries.push((id.to_owned(), names));
            }
            for attribute in &message.attributes {
                let mut names = BTreeSet::new();
                pattern_variables(&attribute.value, &mut names);
                entries.push((format!("{id}.{}", attribute.id.name), names));
            }
            entries
        })
        .collect()
}

pub fn pattern_variables(pattern: &ast::Pattern<&str>, names: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let ast::PatternElement::Placeable { expression } = element {
            expression_variables(expression, names);
        }
    }
}

pub fn expression_variables(expression: &ast::Expression<&str>, names: &mut BTreeSet<String>) {
    match expression {
        ast::Expression::Select { selector, variants } => {
            inline_variables(selector, names);
            for variant in variants {
                pattern_variables(&variant.value, names);
            }
        }
        ast::Expression::Inline(inline) => inline_variables(inline, names),
    }
}

fn inline_variables(inline: &ast::InlineExpression<&str>, names: &mut BTreeSet<String>) {
    match inline {
        ast::InlineExpression::VariableReference { id } => {
            names.insert(id.name.to_owned());
        }
        ast::InlineExpression::Placeable { expression } => expression_variables(expression, names),
        ast::InlineExpression::FunctionReference { arguments, .. } => {
            call_variables(arguments, names);
        }
        ast::InlineExpression::TermReference {
            arguments: Some(arguments),
            ..
        } => call_variables(arguments, names),
        _ => {}
    }
}

fn call_variables(arguments: &ast::CallArguments<&str>, names: &mut BTreeSet<String>) {
    for argument in &arguments.positional {
        inline_variables(argument, names);
    }
    for argument in &arguments.named {
        inline_variables(&argument.value, names);
    }
}

/// The id areas `AGENTS.md` documents ("Catalogs"); an id outside them has no
/// documented owner and is a naming defect.
pub const DOCUMENTED_ID_AREAS: &[&str] = &["error-", "ui-", "hud-", "log-", "cli-", "language-"];

/// Why `id` breaks the catalog naming rule, or `None` when it follows it.
pub fn naming_violation(id: &str) -> Option<&'static str> {
    if id.contains('.') {
        Some("contains a dot")
    } else if !DOCUMENTED_ID_AREAS.iter().any(|area| id.starts_with(area)) {
        Some("does not start with a documented area")
    } else if !id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        Some("is not lowercase ASCII, digits and hyphens")
    } else if id.ends_with('-') || id.contains("--") {
        Some("has an empty hyphen-separated segment")
    } else {
        None
    }
}

pub fn assert_id_naming(id: &str) {
    if let Some(why) = naming_violation(id) {
        panic!("id {id} {why}");
    }
}

/// The catalog ids that carry prototype wording.
///
/// These are the strings of `assets/prototype/` that Preferences and the tray
/// read. Some are already wired to a surface; the rest stay in the catalog as
/// the prototype text for a state no surface has reached yet (an empty list, a
/// folded Help item, a recovery sentence, a recording prompt, a slider name).
/// The orphan detector (`orphan_ids.rs`) allows every id here to remain in the
/// catalog even while no surface reads it, and the parity test
/// (`prototype_parity.rs`) fails when any shipped locale drops one.
pub const PROTOTYPE_IDS: &[&str] = &[
    // The functional header description of the three slogan-free pages.
    "ui-header-desc-layouts",
    "ui-header-desc-shortcuts",
    "ui-header-desc-mouse",
    // Section labels.
    "ui-section-shortcuts",
    "ui-section-empty-shortcuts",
    "ui-section-about-system",
    "ui-section-layouts-preview",
    // Empty lists and the create-rule action.
    "ui-areas-create-rule",
    "ui-label-rule-app",
    "ui-rules-picked-by-click",
    "ui-button-add-layout",
    "ui-preferences-unconnected",
    // Recovery, license, help and debug states.
    "ui-debug-recovery-relaunch-keeps",
    "ui-debug-recovery-reset-layouts-keeps",
    "ui-tooltip-copy-debug-info",
    "ui-help-number-commit",
    // Layout cycle and preview.
    "ui-layout-in-cycle",
    "ui-layout-mark-default",
    "ui-layout-preview-description",
    "ui-layouts-custom-fold-summary",
    // Rule editor and toasts.
    "ui-rule-editor-mode-label",
    "ui-rule-disabled-kept",
    "ui-areas-move-undone",
    // Shortcut recording.
    "ui-shortcut-disable-for",
    "ui-shortcut-needs-modifier",
    "ui-shortcuts-bases-note",
    // Sliders and tooltips.
    "ui-label-hud-duration-slider",
    "ui-label-padding-slider",
    "ui-label-window-margin-size-slider",
    "ui-tooltip-window-margin-size",
    // Area monitor topology.
    "ui-areas-monitor-topology",
    // Window sessions.
    "ui-window-sessions-save",
    "ui-window-sessions-restore",
    "ui-window-sessions-rename",
    "ui-window-sessions-delete",
    "ui-window-sessions-restored",
    "error-session-not-found",
    "error-session-exists",
    "error-session-corrupt",
    "error-session-version",
    "error-session-too-large",
    "error-session-busy",
    "error-session-name",
    "error-session-selection",
    "error-session-write",
];
