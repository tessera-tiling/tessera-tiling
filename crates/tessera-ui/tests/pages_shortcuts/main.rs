// SPDX-License-Identifier: GPL-3.0-or-later
//! The Shortcuts page, declared once: the filter chips, the search entry, one row per command
//! with a recorder leaf, the conflict banner and the hint above the base combinations.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::rc::Rc;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::ModifierNames;
use tessera_ui::preferences::combination_label;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::shortcuts::{
    BASES_ANCHOR, SEARCH_ANCHOR, ShortcutsPageState, anchor_command, base_key_anchor, chip_anchor,
    command_anchor, filter_key, is_shortcut_anchor, page,
};
use tessera_ui::preferences::sections::{
    CommandShortcutRow, ShortcutFilter, ShortcutSubject, describe_command_shortcuts,
    shortcut_filter_choices,
};
use tessera_ui::preferences::{PreferencesModel, ShortcutCollisionRow, ShortcutRegistration};
use tessera_ui::toolkit::component::{NodeKind, NodeState, TextArg, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::fold::FoldState;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Direction, Frame, Rect, Size, TranslationTable, Viewport, solve,
};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::view_model::ShortcutsState;
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

mod chips_and_compact_rows;
#[path = "../common/mod.rs"]
mod common;
mod compact_rows_and_collisions;
mod filter_segments;
mod golden_and_default_state;
mod row_titles_and_anchors;
mod support;

use support::*;
