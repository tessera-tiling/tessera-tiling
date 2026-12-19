// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences shell tree: stable ids, one navigation item per offered section in
//! navigation order, and the frames it solves to at the window size and in the compact form.

use std::collections::HashSet;
use std::fmt::Write as _;

use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::rows::rows;
use tessera_ui::preferences::pages::shell::shell;
use tessera_ui::toolkit::component::{NodeKind, NodeState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::input::control_change;
use tessera_ui::toolkit::layout::{
    Direction, Frame, Hang, Size, TranslationTable, WindowSpec, sidebar_width, solve,
};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::view_model::PreferencesDraft;
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

#[path = "../common/mod.rs"]
mod common;
mod shell_gaps;
mod shell_state;
mod shell_tree;
mod support;

use support::*;
