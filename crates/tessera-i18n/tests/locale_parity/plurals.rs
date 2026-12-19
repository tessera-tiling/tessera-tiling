// SPDX-License-Identifier: GPL-3.0-or-later
//! Plural select coverage: Russian needs four categories, CJK none beyond `other`.

use std::collections::BTreeSet;

use fluent_syntax::{ast, parser};
use tessera_i18n::manifest;

/// Variant keys of every select expression in `pattern`, nested ones included.
fn select_keys(pattern: &ast::Pattern<&str>, found: &mut Vec<BTreeSet<String>>) {
    for element in &pattern.elements {
        if let ast::PatternElement::Placeable { expression } = element {
            expression_select_keys(expression, found);
        }
    }
}

fn expression_select_keys(expression: &ast::Expression<&str>, found: &mut Vec<BTreeSet<String>>) {
    match expression {
        ast::Expression::Select { variants, .. } => {
            found.push(
                variants
                    .iter()
                    .map(|variant| match &variant.key {
                        ast::VariantKey::Identifier { name }
                        | ast::VariantKey::NumberLiteral { value: name } => (*name).to_owned(),
                    })
                    .collect(),
            );
            for variant in variants {
                select_keys(&variant.value, found);
            }
        }
        ast::Expression::Inline(ast::InlineExpression::Placeable { expression }) => {
            expression_select_keys(expression, found);
        }
        ast::Expression::Inline(_) => {}
    }
}

/// Russian has four plural categories; a select that keys on any CLDR category but lacks one of
/// these falls to `*[other]` for the counts it forgot (`[many]` for 0, 5, 11, ...).
const RUSSIAN_CATEGORIES: [&str; 4] = ["one", "few", "many", "other"];

/// `id: missing [...]` for every plural select of `source` that lacks a Russian category.
fn russian_plural_gaps(source: &str) -> Vec<String> {
    let resource = parser::parse(source).expect("valid Fluent catalog");
    let mut gaps = Vec::new();
    for entry in &resource.body {
        let ast::Entry::Message(message) = entry else {
            continue;
        };
        let patterns = message
            .value
            .iter()
            .chain(message.attributes.iter().map(|attribute| &attribute.value));
        for pattern in patterns {
            let mut selects = Vec::new();
            select_keys(pattern, &mut selects);
            for keys in selects {
                let keyed_on_plural = keys
                    .iter()
                    .any(|key| matches!(key.as_str(), "zero" | "one" | "two" | "few" | "many"));
                let missing: Vec<_> = RUSSIAN_CATEGORIES
                    .iter()
                    .filter(|category| !keys.contains(**category))
                    .collect();
                if keyed_on_plural && !missing.is_empty() {
                    gaps.push(format!("{}: missing {missing:?}", message.id.name));
                }
            }
        }
    }
    gaps
}

#[test]
fn every_russian_plural_select_names_one_few_many_and_other() {
    let gaps = russian_plural_gaps(manifest::catalog_source("ru").expect("ru is shipped"));
    assert!(
        gaps.is_empty(),
        "ru plural selects without every category: {gaps:?}"
    );
}

#[test]
fn a_russian_plural_select_without_few_is_detected() {
    let source = "ui-sample = { $count ->\n    [one] { $count } файл\n    [many] { $count } файлов\n   *[other] { $count } файла\n}\n";
    assert_eq!(
        russian_plural_gaps(source),
        vec!["ui-sample: missing [\"few\"]".to_owned()]
    );
}

/// CLDR gives ja, ko and zh-CN only `other`: a `[one]` variant there is dead.
#[test]
fn cjk_catalogs_have_no_one_variant() {
    for locale in ["ja", "ko", "zh-CN"] {
        let source = manifest::catalog_source(locale).expect("locale is shipped");
        let resource = parser::parse(source).expect("valid Fluent catalog");
        for entry in &resource.body {
            let ast::Entry::Message(message) = entry else {
                continue;
            };
            let mut selects = Vec::new();
            for pattern in message
                .value
                .iter()
                .chain(message.attributes.iter().map(|a| &a.value))
            {
                select_keys(pattern, &mut selects);
            }
            assert!(
                !selects.iter().flatten().any(|key| key == "one"),
                "{locale}: {} has a dead [one] variant",
                message.id.name
            );
        }
    }
}
