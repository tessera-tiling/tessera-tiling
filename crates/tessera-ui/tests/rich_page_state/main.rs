// SPDX-License-Identifier: GPL-3.0-or-later
//! State of the rich preference pages (layout gallery, rules editor, diagnostics): provider
//! independent, so these run on every CI leg. Moved from the Linux-only Qt test binary.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use tessera_core::conciliation::{Divergence, DivergenceKind};
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId};
use tessera_i18n::Localizer;
use tessera_settings::RemovedFloatingRule;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::{
    ClickPickOutcome, DiagnosticRow, DiagnosticSummary, DiagnosticsState, DivergenceRow,
    FloatCause, LayoutsGallery, Margins, OpenWindowRow, OpenWindows, PreferencesChange,
    PreferencesModel, RuleCondition, RuleEffect, RuleVerdict, RulesState, WindowPicker,
    WorkspaceAssignmentRow, divergence_text, rule_effect_label,
};
use tessera_ui::preview::{build_scene, render_svg};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ShortcutAction, ShortcutActionExt, ShortcutCollisionRow};
use tessera_ui_test_support::test_support::rules_session::RulesRig;

use crate::rules::{assignment, bundle};

#[path = "../common/mod.rs"]
mod common;
use common::rules;

mod add_rule;
mod diagnostics_and_rules_state;
mod layout_gallery;
mod layout_table;
mod layout_texts;
mod support;

use support::*;
