// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules page: the button that adds a rule, the verdict of the rules on an open
//! window, the rules that open a window on an area, the exceptions to the default, the undo
//! notice of a removal and the default for the windows no rule names. Which row is a list row,
//! which carries a pill and which a button is decided here by node kind and look, never by a
//! provider.
//!
//! A rule is one row per title, keyed by the source that holds it (the rule's own switch id)
//! and the position of the title there, so a row keeps its identity when another is removed.
//! The pages below the editor ([`super::rule_editor`]) share the texts built here.
//!
//! The lengths of the parts are [`DrawnValues::rules`] (`.tester`, `.verdict`, `.rule-row`,
//! `.fx`, `.empty`); a part that has none of its own takes [`DrawnValues::areas`].
//!
//! [`DrawnValues::rules`]: crate::toolkit::drawn::DrawnValues::rules
//! [`DrawnValues::areas`]: crate::toolkit::drawn::DrawnValues::areas

use crate::preferences::FloatCause;
use crate::preferences::RULES_NEW_ID;
use crate::preferences::edit::ControlId;
use crate::preferences::navigation::SectionId;
use crate::preferences::pages::notices::toast;
use crate::preferences::pages::shell::{headed, page_head_line};
use crate::preferences::{
    NumericField, OpenWindowRow, OpenWindows, PreferencesModel, RuleCondition, RuleRow, RuleSource,
    RulesState, length_unit_message_on,
};
use crate::toolkit::app_glyph::AppGlyph;
use crate::toolkit::component::{
    HeadingLevel, Level, Live, Look, NodeKind, NodeState, NumberState, Role, Symbol, SymbolInk,
    TextArg, TextRef, TreeNode,
};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, Span, Weight};
use crate::toolkit::names::{Color, Measure, Spacing, Text};
use tessera_i18n::BASE_KEYS;

mod state;
use state::RuleAction;
pub(super) use state::{Field, Message};
pub(super) type Commands = super::bindings::Bindings<Message>;
pub(super) fn command(
    bindings: &mut Commands,
    message: Message,
    id: NodeId,
    kind: NodeKind,
    text: tessera_i18n::Message,
) -> TreeNode {
    bindings
        .control(id, kind, message)
        .with_text(TextRef::new(text))
}

pub use state::RulesPageState;

mod ids;
mod listing;
mod rows;
mod sections;
mod tester;
pub use ids::*;
use listing::*;
pub(in crate::preferences::pages) use rows::*;
use sections::*;
use tester::*;

pub(super) fn short_title(title: &str) -> String {
    tessera_core::text::sanitize_text(title, Measure::RULE_MATCH_CHARS)
}

pub(super) fn short_area_title(title: &str) -> String {
    tessera_core::text::sanitize_text(title, Measure::AREAS_WINDOW_TITLE_CHARS)
}

pub(super) fn safe_title(title: &str) -> String {
    tessera_core::text::sanitize_text(title, tessera_core::text::WINDOW_LABEL_MAX_CHARS)
}

/// The Rules page under `content`: a group of the page convention, with the undo notice of a
/// removal as its overlay. `threshold_draft` is the text typed into the small-window limit
/// that the page did not take.
pub fn page(
    content: &NodeId,
    state: &RulesState,
    model: &PreferencesModel,
    tested: Option<usize>,
    threshold_draft: Option<&str>,
) -> TreeNode {
    build(
        &mut Commands::default(),
        content,
        state,
        model,
        tested,
        threshold_draft,
    )
}
pub(super) fn build(
    bindings: &mut Commands,
    content: &NodeId,
    state: &RulesState,
    model: &PreferencesModel,
    tested: Option<usize>,
    threshold_draft: Option<&str>,
) -> TreeNode {
    let id = page_id(content);
    let exceptions = state.exception_rows();
    let areas = state.area_rows();
    let mut page = TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(test(bindings, state, model, &id, tested));
    if state.lists_areas() {
        page = page.with_child(list(
            bindings,
            state,
            &id,
            Listing {
                kind: ListingKind::Areas,
                anchor: "rules.area-order",
                title: tessera_i18n::ids::UI_RULES_AREA_TITLE,
                hint: tessera_i18n::ids::UI_RULES_AREA_HINT,
                more: TextRef::new(tessera_i18n::ids::UI_RULES_ORDER_KEYS).arg(
                    "modifier",
                    TextArg::Text(super::shortcuts::base_key_text(
                        BASE_KEYS[1].1,
                        model.general.terms.modifier_names,
                    )),
                ),
                empty: (
                    tessera_i18n::ids::UI_RULES_AREA_EMPTY_TITLE,
                    tessera_i18n::ids::UI_RULES_AREA_EMPTY_HINT,
                ),
                action: None,
            },
            &areas,
        ));
    }
    page = page
        .with_child(list(
            bindings,
            state,
            &id,
            Listing {
                kind: ListingKind::Exceptions,
                anchor: "rules.list",
                title: tessera_i18n::ids::UI_RULES_EXCEPTIONS_TITLE,
                hint: tessera_i18n::ids::UI_RULES_EXCEPTIONS_HINT,
                more: TextRef::new(tessera_i18n::ids::UI_RULES_EXCEPTIONS_DESCRIPTION)
                    .arg("effect", TextArg::Text(state.exception_text())),
                empty: (
                    tessera_i18n::ids::UI_RULES_EXCEPTIONS_EMPTY_TITLE,
                    tessera_i18n::ids::UI_RULES_EXCEPTIONS_EMPTY_HINT,
                ),
                action: Some(tessera_i18n::ids::UI_RULES_EMPTY_ACTION),
            },
            &exceptions,
        ))
        .with_child(others(bindings, state, model, &id, threshold_draft));
    if state.has_undo() {
        let notice = toast(
            &id,
            "removed",
            Level::Info,
            TextRef::new(tessera_i18n::ids::UI_RULES_REMOVED),
            Some(TextRef::new(tessera_i18n::ids::UI_RULES_UNDO)),
        );
        for action in &notice.children {
            bindings.0.insert(action.id.clone(), Message::Undo);
        }
        page = page.with_child(notice);
    }
    let new = command(
        bindings,
        Message::New,
        new_id(&id),
        NodeKind::Button,
        RULES_NEW_ID,
    )
    .with_symbol(Symbol::Plus)
    .with_prominent();
    headed(page, SectionId::Rules, model, Some(new))
}
