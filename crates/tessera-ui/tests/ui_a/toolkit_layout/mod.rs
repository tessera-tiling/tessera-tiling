// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout resolver: structure declared in the tree plus a table of native values gives
//! frames that never overlap, stay inside the viewport and mirror exactly in right-to-left.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::num::NonZeroU16;

use tessera_ui::toolkit::component::{Look, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Align, Axis, Compact, ContainerHint, Direction, Frame, Inset, LayoutSpec, Rect, Region, Size,
    SizeRule, Span, TranslationTable, Viewport, WindowSpec, container_hints, shown, solve,
};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
use tessera_ui::toolkit::reference::reference_trees;

mod compact_hints;
mod goldens_and_tokens;
mod level_segments;
mod row_wrapping;
mod support;

use support::*;
