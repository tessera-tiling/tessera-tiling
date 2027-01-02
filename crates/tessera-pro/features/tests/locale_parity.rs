// SPDX-License-Identifier: Elastic-2.0
//! Every Pro catalog exposes the Fluent messages and variables of the English one.

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::{ast, parser};
use tessera_app_test_support::{assert_eq, assert_ne};
use tessera_i18n::{FALLBACK_LOCALE, FluentArgs, Localizer, check_bundles, shipped_locales};
use tessera_pro::i18n::{BUNDLE, ids, register};

#[path = "../../../tessera-i18n/tests/support/address_form.rs"]
mod address_form;

/// Ids any language may leave as in English: the name of the paid edition and the command line
/// the agent is configured with.
const SHARED_TEXT_KEYS: &[&str] = &[
    "ui-pro-heading",
    "ui-nav-label-pro",
    "ui-mcp-command",
    // System names and the printed names of Mac modifier keys.
    "ui-sync-macos",
    "ui-sync-windows",
    "ui-sync-linux",
    "ui-sync-control",
    "ui-sync-option",
    "ui-sync-shift",
    "ui-sync-command",
    // The number and the localized unit stay together.
    "ui-sync-size",
    // Joins the already localized name of a computer and its value with a colon.
    "ui-sync-there",
    // Joins the already localized name of a setting and its value with a colon.
    "ui-profiles-set",
    // Join the already localized parts of the sentence that says why a profile applies.
    "ui-pe-because",
    "ui-pe-comma",
    "ui-pe-moment",
    "ui-pe-range",
    "ui-pe-unread",
    // Command syntax, the same in every language.
    "cli-help-layout",
    "cli-help-license",
    "cli-help-mcp",
    "cli-help-profile",
    "cli-help-session",
    "cli-help-sync",
];

fn source(locale: &str) -> &'static str {
    (BUNDLE.source)(locale).unwrap_or_else(|| panic!("the Pro catalogs ship {locale}"))
}

/// The variables of every message value (`id`) and attribute (`id.attr`), with its text.
fn entries(source: &str) -> BTreeMap<String, (BTreeSet<String>, String)> {
    let resource = parser::parse(source).expect("valid Fluent catalog");
    let mut entries = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for entry in &resource.body {
        let ast::Entry::Message(message) = entry else {
            continue;
        };
        let id = message.id.name;
        assert!(seen.insert(id), "duplicate message {id}");
        if let Some(value) = &message.value {
            entries.insert(id.to_owned(), pattern(value));
        }
        for attribute in &message.attributes {
            entries.insert(
                format!("{id}.{}", attribute.id.name),
                pattern(&attribute.value),
            );
        }
    }
    entries
}

fn pattern(pattern: &ast::Pattern<&str>) -> (BTreeSet<String>, String) {
    let mut variables = BTreeSet::new();
    let mut text = String::new();
    walk(pattern, &mut variables, &mut text);
    (variables, text)
}

fn walk(pattern: &ast::Pattern<&str>, variables: &mut BTreeSet<String>, text: &mut String) {
    for element in &pattern.elements {
        match element {
            ast::PatternElement::TextElement { value } => text.push_str(value),
            ast::PatternElement::Placeable { expression } => {
                expression_variables(expression, variables, text);
            }
        }
    }
}

fn expression_variables(
    expression: &ast::Expression<&str>,
    variables: &mut BTreeSet<String>,
    text: &mut String,
) {
    let inline = match expression {
        ast::Expression::Select { selector, variants } => {
            for variant in variants {
                walk(&variant.value, variables, text);
            }
            selector
        }
        ast::Expression::Inline(inline) => inline,
    };
    match inline {
        ast::InlineExpression::VariableReference { id } => {
            variables.insert(id.name.to_owned());
        }
        ast::InlineExpression::FunctionReference { arguments, .. } => {
            for argument in &arguments.positional {
                expression_variables(&ast::Expression::Inline(argument.clone()), variables, text);
            }
        }
        ast::InlineExpression::Placeable { expression } => {
            expression_variables(expression, variables, text);
        }
        _ => {}
    }
}

#[test]
fn every_locale_has_every_english_pro_message_with_identical_variables() {
    let english = entries(source(FALLBACK_LOCALE));
    for locale in shipped_locales() {
        let catalog = entries(source(locale));
        let variables = |entries: &BTreeMap<String, (BTreeSet<String>, String)>| {
            entries
                .iter()
                .map(|(id, (variables, _))| (id.clone(), variables.clone()))
                .collect::<BTreeMap<_, _>>()
        };
        assert_eq!(variables(&catalog), variables(&english), "{locale}");
    }
}

#[test]
fn every_pro_message_is_translated_in_each_locale() {
    let english = entries(source(FALLBACK_LOCALE));
    for locale in shipped_locales()
        .into_iter()
        .filter(|l| *l != FALLBACK_LOCALE)
    {
        let catalog = entries(source(locale));
        let untranslated: Vec<_> = english
            .iter()
            .filter(|(id, (_, text))| {
                catalog.get(*id).map(|(_, t)| t) == Some(text)
                    && !SHARED_TEXT_KEYS.contains(&id.split('.').next().unwrap_or(id))
            })
            .map(|(id, _)| id.clone())
            .collect();
        assert!(untranslated.is_empty(), "{locale}: {untranslated:?}");
    }
}

#[test]
fn the_pro_locale_catalogs_define_no_core_id() {
    assert_eq!(check_bundles(&[BUNDLE]), Ok(()));
}

#[test]
fn every_pro_id_resolves_in_each_locale_once_registered() {
    register();
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for id in ids::ALL {
            assert_ne!(
                localizer.text_with(id.as_str(), &FluentArgs::new()),
                id.as_str(),
                "{locale}"
            );
            assert_eq!(tessera_i18n::Message::new(id.as_str()), Ok(*id));
        }
    }
}

#[test]
fn every_pro_catalog_addresses_the_person_in_one_form() {
    let wrong: Vec<_> = shipped_locales()
        .into_iter()
        .flat_map(|locale| {
            entries(source(locale))
                .into_iter()
                .filter_map(move |(id, (_, text))| {
                    address_form::wrong_form(locale, &text).map(|word| (locale, id, word))
                })
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn about_names_the_official_agreement_without_activation() {
    let notice = tessera_pro::extensions().program_license();
    assert_eq!(notice.name, "Tessera EULA");
    assert_eq!(
        Localizer::with_locale("en").text(notice.summary),
        r#"This program is under the Tessera End User License Agreement. Its core is free software under the GNU General Public License, version 3 or later. Third-party components keep their own licenses. The software is provided "as is", without warranty of any kind."#
    );
}

#[test]
fn about_license_summary_fits_whole_words_at_430_pixels() {
    use tessera_ui::preferences::{AboutState, PreferencesModel, pages::about::page};
    use tessera_ui::toolkit::component::Tree;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
    use tessera_ui_test_support::test_support::TestTable;

    let notice = tessera_pro::extensions().program_license();
    for locale in ["de", "ru"] {
        let localizer = Localizer::with_locale(locale);
        let mut model = PreferencesModel::new(&localizer);
        model.program_license = notice;
        let mut state = AboutState::new(model.clone(), Localizer::with_locale(locale).into());
        let content = NodeId::root(Surface::Preferences);
        let root = page(&content, &state, &model);
        let closed = Tree::new(root.clone()).unwrap();
        let fold = &closed.node_of_anchor("about.license").unwrap().id;
        assert!(state.toggle_fold(&root.id, fold));
        let tree = Tree::new(page(&content, &state, &model)).unwrap();
        let id = fold.child("body").child("text");
        let text = tree
            .get(&id)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .resolve(&localizer);
        assert_eq!(text, localizer.text(notice.summary));
        // Fixed metrics exercise the core solver independently of native font measurement.
        let words: Vec<_> = text
            .split_whitespace()
            .map(|word| u32::try_from(word.chars().count()).unwrap() * 8)
            .collect();
        let height = |width: u32| {
            let mut line = 0;
            let mut lines = 1;
            for &word in &words {
                if line > 0 && line + 8 + word > width {
                    lines += 1;
                    line = 0;
                }
                if line > 0 {
                    line += 8;
                }
                line += word;
            }
            lines * 18
        };
        let frames = solve(
            &tree,
            &TestTable,
            Viewport {
                size: Size {
                    width: 430,
                    height: 900,
                },
                compact: true,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |node, width| {
                if node.id == id {
                    Size {
                        width,
                        height: height(width),
                    }
                } else {
                    Size {
                        width: 80,
                        height: 18,
                    }
                }
            },
        );
        let rect = frames.iter().find(|frame| frame.id == id).unwrap().rect;
        assert!(rect.x + rect.width <= 430, "{locale}: {rect:?}");
        assert!(
            words.iter().all(|&word| word <= rect.width),
            "{locale}: {rect:?}"
        );
        assert!(height(rect.width) <= rect.height, "{locale}: {rect:?}");
    }
}
