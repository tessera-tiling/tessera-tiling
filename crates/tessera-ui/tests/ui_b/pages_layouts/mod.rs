// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page, declared once: the gallery of the cycle, the choice that adds a layout,
//! the cycle keys and the "Where to use" table, all from `CycleState` and the model.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::pages::layouts::{self, Refusals, cell_change};
use tessera_ui::preferences::{
    ArrangementChoice, CycleState, PreferencesModel, WorkspaceLayoutRow,
};
use tessera_ui::toolkit::component::{
    HeadingLevel, Look, NodeKind, NodeState, TextArg, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Compact, Direction, Frame, Rect, Size, SizeRule, Viewport, solve,
};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

mod accent_previews;
mod golden_and_table;
mod support;
mod table_and_folder;

use support::*;
