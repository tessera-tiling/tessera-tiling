// SPDX-License-Identifier: GPL-3.0-or-later
//! The abstract factory and the realizer: a tree becomes one peer per node, and a changed
//! tree changes the peers that exist instead of building the surface again.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use strum::IntoEnumIterator;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::diagram::RowDiagram;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::rows::refusal;
use tessera_ui::toolkit::component::{
    ChoiceOption, Level, Miniature, MonitorRect, MonitorTopology, NodeKind, NodeState, NumberState,
    PreviewFrame, Symbol, TextArg, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ResolvedOption, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Frame, Rect, SizeRule, container_hints};
use tessera_ui::toolkit::names::{ControlSize, Measure};
use tessera_ui::toolkit::realize::{Placement, RealizeError, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui::tray::TrayShortcut;
use tessera_ui_test_support::test_support::{Call, RecordingFactory, RecordingPeer};

mod described_by;
mod realization;
mod refusal_and_accessible_names;
mod support;

use support::*;
