// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules page and the rule editor, each declared once as a tree: stable ids, the spacing
//! names the owner's report asks for, one dialog size no form state can shrink, and the
//! catalog ids every node reads.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::rc::Rc;

use tessera_core::rules::literal_title_pattern;
use tessera_i18n::{FluentArgs, Localizer, shipped_locales};
use tessera_settings::FloatingBundle;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::rule_editor::EditorView;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::pages::{notices, rule_editor, rules};
use tessera_ui::preferences::rule_form::{RuleForm, RuleMatch};
use tessera_ui::preferences::{
    ClickPickOutcome, NumericField, OpenWindowRow, OpenWindows, PreferencesModel, RulesState,
    WindowPicker, WorkspaceAssignmentRow, length_unit_message_on,
};
use tessera_ui::toolkit::component::{
    HeadingLevel, Level, Look, NodeKind, NodeState, NumberState, Symbol, TextArg, TextRef, Tree,
    TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Compact, Direction, Frame, Size, Span, TranslationTable, Viewport, Weight, dialog_size,
    solve,
};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
use tessera_ui_test_support::test_support::session::Rig;

mod copy_slots;
mod editor_fields;
mod row_buttons_and_texts;
mod row_summary;
mod small_window_numbers;
mod support;
mod verdicts_and_defaults;

use support::*;
