// SPDX-License-Identifier: GPL-3.0-or-later
//! The generic rows of a Preferences page, declared once: a group per run of controls, a row
//! per control with the node its kind asks for, ids by control id, spacing by name.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::edit::slider_bounds;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::rows as rows_page;
use tessera_ui::preferences::pages::rows::{RowsError, popup_help_id, popup_id, refusal, rows};
use tessera_ui::toolkit::component::{Level, NodeKind, NodeState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Compact, Direction, Frame, Rect, Size, TranslationTable, Viewport, solve,
};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::view_model::{
    ControlKind, LAYOUTS_WHERE_TITLE, PreferencesDraft, PreferencesPage, SectionControlDescriptor,
    drawn_by_page, is_header_control, is_workspace_row,
};
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

#[path = "../common/mod.rs"]
mod common;
mod number_rows;
mod page_goldens;
mod slider_wrapping;
mod support;

use support::*;
