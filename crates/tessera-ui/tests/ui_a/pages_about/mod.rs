// SPDX-License-Identifier: GPL-3.0-or-later
//! The About page, declared once: the identity card, the Session card of the snapshot, the
//! warnings of the session and the group of actions.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::Arc;

use tessera_core::conciliation::{Divergence, DivergenceKind};
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::WorkspaceId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::integration::{
    Confirmed, IntegrationAction, IntegrationError, IntegrationHandle, IntegrationKind,
    IntegrationOutcome, IntegrationProvider, IntegrationState, IntegrationStatus,
};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::about::{self, page};
use tessera_ui::preferences::pages::integration;
use tessera_ui::preferences::{
    AboutState, BackendFacts, DiagnosticRow, DivergenceRow, PreferencesModel, ShortcutAction,
    ShortcutCollisionRow,
};
use tessera_ui::toolkit::component::{
    NodeKind, NodeState, Symbol, TextArg, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Direction, Frame, Rect, Size, SizeRule, Viewport, Weight, solve,
};
use tessera_ui::toolkit::names::{Measure, Text};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::view_model::SettingsRequest;
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

mod compact_layout;
mod copy_slots;
mod debug_switch;
mod golden_and_facts;
mod integration_group;
mod refresh_status;
mod support;
mod warnings;

use support::*;
mod new_version;
