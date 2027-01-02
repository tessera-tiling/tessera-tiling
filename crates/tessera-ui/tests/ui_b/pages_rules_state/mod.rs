// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the Rules page and its editor: every neutral event the page and the dialog
//! take, the trees they answer with and what they ask the session for.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_ui::PickStartError;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::pages::{rule_editor, rules};
use tessera_ui::preferences::{
    ChangeFailure, ClickPickOutcome, NumericField, OpenWindowRow, OpenWindows, PreferencesChange,
    PreferencesModel, RuleCondition, RuleEffect, RuleSource, RulesState, WindowPicker,
    WorkspaceAssignmentRow,
};
use tessera_ui::toolkit::component::{
    NodeKind, NodeState, NumberState, TextArg, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::view_model::RulesRequest;
use tessera_ui_test_support::test_support::session::Rig;

mod drops;
mod keys;
mod language_and_small_window;
mod monitor_rules;
mod pick_on_leave;
mod save_and_apply;
mod support;
mod tester_and_editor;

use support::*;
