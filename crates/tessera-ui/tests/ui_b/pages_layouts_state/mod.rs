// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the Layouts page: every neutral event the page takes, the tree it answers with
//! and what it asks the session for.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::layouts::{self, page_id};
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::{
    ArrangementChoice, CycleState, LAYOUT_ENTRIES, PreferencesChange, PreferencesModel,
    WorkspaceLayoutRow,
};
use tessera_ui::toolkit::component::{
    Level, NodeKind, NodeState, Symbol, TextArg, TextRef, TreeNode,
};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::PreferencesDraft;
use tessera_ui_test_support::test_support::session::Rig;

mod capacity_and_samples;
mod card_actions;
mod support;
mod unsaved_values;

use support::*;
