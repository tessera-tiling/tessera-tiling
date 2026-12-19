// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(dead_code)]
pub(crate) mod fake_provider;
pub(crate) mod rules;
pub(crate) mod translation;
pub(crate) mod tray_tree;

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::{ast, parser};

pub(crate) type VariablesById = BTreeMap<String, BTreeSet<String>>;

pub(crate) fn variables_by_id(source: &str) -> VariablesById {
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

fn pattern_variables(pattern: &ast::Pattern<&str>, names: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let ast::PatternElement::Placeable { expression } = element {
            expression_variables(expression, names);
        }
    }
}

fn expression_variables(expression: &ast::Expression<&str>, names: &mut BTreeSet<String>) {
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
