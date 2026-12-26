// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Areas and windows" page, declared once: the board, the filter, the windows of the card
//! shown, the bar of the selection and the notice of the last move, all from `AreasState`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::pages::areas::{
    MonitorTabs, board_layout, page as page_with, unavailable,
};
use tessera_ui::preferences::{
    AreaFilter, AreaMoveOutcome, AreasState, OpenWindowRow, OpenWindows, PreferencesModel,
    WindowPlacement, layout_message,
};
use tessera_ui::toolkit::component::{
    Level, Look, NodeKind, NodeState, TextArg, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Compact, Direction, Frame, Hang, Rect, Size, SizeRule, Viewport, container_hints, solve,
};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

mod golden_and_filters;
mod miniatures_and_cards;
mod support;

use support::*;
