// SPDX-License-Identifier: GPL-3.0-or-later
//! Every shipped catalog must expose the Fluent messages and variables of the English one.

use std::collections::BTreeMap;

use fluent_syntax::{ast, parser};
use tessera_i18n::shipped_locales;

#[path = "../common/mod.rs"]
mod common;
mod glossary;
mod keys;
mod plurals;
mod retired_terms;
mod script;

/// Ids any language may leave as in English: the program name, product names
/// and key names (German writes `Strg K` for `Ctrl K`, most keep it), and the
/// lines that only join placeables with a colon (`ui-preference-pending`
/// and the window picker's candidate names), which most languages punctuate the same way (French
/// spaces it with U+00A0, Japanese and Chinese use U+FF1A, so they differ). `ui-section-destination-group`
/// only wraps the destination in parentheses (German uses a dash, Japanese and Chinese full-width
/// parentheses, the rest keep the ASCII pair). `ui-caption-with-unit` is the same pair around a unit
/// (Japanese, Korean and Chinese full-width without a space).
const SHARED_TEXT_KEYS: &[&str] = &[
    // Only puts the product name before an already localized announcement.
    "hud-spoken",
    // Only join two already localized parts with a middle dot.
    "ui-tray-state-line",
    // Joins an entry's already localized label and reason with a full stop (full-width in CJK).
    "ui-tray-attention-name",
    // Joins a warning's already localized title and note with an em dash.
    "ui-about-warning-line",
    // The area card's caption joins already localized parts with a middle dot.
    "ui-areas-card-caption-2",
    "ui-areas-card-caption-3",
    "ui-about-fold-license-note",
    "ui-about-version-line",
    "hud-card-detail",
    // The session joins the names it already carries: the desktop, the display server and
    // the system, which no language translates.
    "ui-about-session-desktop",
    "ui-about-session-macos",
    "ui-about-session-windows",
    // "Layout: " is the loanword in Italian and Portuguese.
    "ui-tray-layout",
    // The word "layout" under a card's name is the loanword in Italian and Portuguese.
    "hud-card-detail-layout",
    // "…, layout …" is the loanword in Italian and Portuguese.
    "ui-tray-tooltip",
    "cli-error-prefix",
    "ui-nav-brand",
    // A finished string the user or the program wrote, which the message only carries.
    "ui-verbatim",
    // One item of the list of windows a rule reaches: the list mark then the window label, both
    // already resolved; the message only joins them with a space.
    "ui-rule-editor-preview-item",
    "ui-nav-label-general",
    "ui-nav-search-shortcut",
    // A key chord (Alt+↑) is the same symbols in every language.
    "ui-rules-order-key-up",
    "ui-rules-order-key-down",
    // "{ $page } — Tessera": the page name then the brand, which no locale translates.
    "ui-preferences-window-title",
    "ui-preference-pending",
    // Joins already localized window, rule, and outcome labels with an arrow.
    "ui-rules-verdict-chain",
    "ui-section-destination-group",
    "ui-caption-with-unit",
    // A number and the percent sign.
    "ui-layouts-main-pane-size-value",
    "ui-form-label",
    "ui-ui-style-adwaita",
    "ui-ui-style-qt",
    "ui-ui-style-appkit",
    "ui-ui-style-gtk",
    "ui-ui-style-winui",
    "ui-ui-style-iced",
    "ui-rules-row-detail",
    "ui-rules-row-sentence",
    "ui-rules-row-condition",
    "ui-rules-card-detail",
    "ui-window-picker-candidate",
    // The length units are the symbols `px`, `pt` and `mm` in every language.
    "ui-unit-pixels",
    "ui-unit-points",
    "ui-unit-millimeters",
    // The percent sign is the same symbol in every language.
    "ui-unit-percent",
    // The size of a monitor is two numbers and the multiplication sign.
    "ui-areas-card-resolution",
    // The millisecond symbol `ms` is the same in the Latin-script languages.
    "ui-unit-milliseconds",
    // "Application" and "Session" are the same word in French.
    "ui-tab-application",
    "ui-tab-session",
    // "Section" is the same word in French.
    "ui-nav-section",
    "ui-label-assignment-id",
    // The Diagnostics "Session" group is the French word too; "Layout" is the loanword in
    // Italian and Portuguese.
    "ui-section-debug-summary",
    "ui-debug-session-row-layout",
    // Keycaps printed the same on every keyboard.
    "ui-key-ctrl",
    "ui-key-alt",
    "ui-key-super",
    "ui-key-win",
    "ui-key-tab",
    "ui-key-escape",
    // The direction a language runs in is the token `ltr` or `rtl`, not prose.
    "language-direction",
];

#[path = "../support/address_form.rs"]
mod address_form;
#[path = "../support/borrowed_text.rs"]
mod borrowed_text;

/// Every shipped locale except English, the source of every other catalog.
fn translations() -> Vec<&'static str> {
    shipped_locales()
        .into_iter()
        .filter(|locale| *locale != "en")
        .collect()
}

fn text_by_id(source: &str) -> BTreeMap<String, String> {
    let resource = parser::parse(source).expect("valid Fluent catalog");
    resource
        .body
        .iter()
        .filter_map(|entry| match entry {
            ast::Entry::Message(message) => Some(message),
            _ => None,
        })
        .map(|message| {
            let mut text = String::new();
            if let Some(value) = &message.value {
                pattern_text(value, &mut text);
            }
            for attribute in &message.attributes {
                text.push('\n');
                text.push_str(attribute.id.name);
                text.push('=');
                pattern_text(&attribute.value, &mut text);
            }
            (message.id.name.to_owned(), text)
        })
        .collect()
}

fn pattern_text(pattern: &ast::Pattern<&str>, text: &mut String) {
    for element in &pattern.elements {
        match element {
            ast::PatternElement::TextElement { value } => text.push_str(value),
            ast::PatternElement::Placeable { expression } => expression_text(expression, text),
        }
    }
}

fn expression_text(expression: &ast::Expression<&str>, text: &mut String) {
    match expression {
        ast::Expression::Select { selector, variants } => {
            text.push('{');
            inline_text(selector, text);
            for variant in variants {
                text.push('|');
                pattern_text(&variant.value, text);
            }
            text.push('}');
        }
        ast::Expression::Inline(inline) => inline_text(inline, text),
    }
}

fn inline_text(inline: &ast::InlineExpression<&str>, text: &mut String) {
    match inline {
        ast::InlineExpression::VariableReference { id } => {
            text.push('{');
            text.push('$');
            text.push_str(id.name);
            text.push('}');
        }
        ast::InlineExpression::Placeable { expression } => expression_text(expression, text),
        ast::InlineExpression::FunctionReference { id, arguments } => {
            text.push('{');
            text.push_str(id.name);
            for argument in &arguments.positional {
                text.push(' ');
                inline_text(argument, text);
            }
            text.push('}');
        }
        ast::InlineExpression::TermReference {
            id,
            attribute,
            arguments,
        } => {
            text.push('{');
            text.push('-');
            text.push_str(id.name);
            if let Some(attribute) = attribute {
                text.push('.');
                text.push_str(attribute.name);
            }
            if let Some(arguments) = arguments {
                for argument in &arguments.positional {
                    text.push(' ');
                    inline_text(argument, text);
                }
            }
            text.push('}');
        }
        ast::InlineExpression::MessageReference { id, attribute } => {
            text.push('{');
            text.push_str(id.name);
            if let Some(attribute) = attribute {
                text.push('.');
                text.push_str(attribute.name);
            }
            text.push('}');
        }
        ast::InlineExpression::StringLiteral { value } => text.push_str(value),
        ast::InlineExpression::NumberLiteral { value } => text.push_str(value),
    }
}

#[test]
fn every_catalog_addresses_the_person_in_one_form() {
    let wrong: Vec<_> = shipped_locales()
        .into_iter()
        .flat_map(|locale| {
            text_by_id(tessera_i18n::manifest::catalog_source(locale).expect("locale catalog"))
                .into_iter()
                .filter_map(move |(id, text)| {
                    address_form::wrong_form(locale, &text).map(|word| (locale, id, word))
                })
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn the_other_form_of_address_is_found() {
    for (locale, wrong, right) in [
        (
            "de",
            "Aktiviere den Schlüssel.",
            "Aktivieren Sie den Schlüssel.",
        ),
        (
            "de",
            "Tessera ordnet deine Fenster.",
            "Tessera ordnet Ihre Fenster.",
        ),
        ("es", "Ejecute el comando.", "Ejecuta el comando."),
        ("es", "Su licencia", "La ventana vuelve a su monitor."),
        (
            "fr",
            "Tessera gère tes fenêtres.",
            "Tessera gère toutes les fenêtres.",
        ),
        ("zh-CN", "保存你的设置。", "保存您的设置。"),
    ] {
        assert!(address_form::wrong_form(locale, wrong).is_some(), "{wrong}");
        assert_eq!(address_form::wrong_form(locale, right), None, "{right}");
    }
}
