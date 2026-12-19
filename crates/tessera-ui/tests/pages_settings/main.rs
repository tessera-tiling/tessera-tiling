// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings pages and the state that shows them: the tree of the
//! Application, Appearance and Mouse pages, the permission consent and the
//! integration group, each pinned by id, order, kind and `LayoutSpec`, with the frames they
//! solve to; then every state transition the state object owns.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use tessera_i18n::Localizer;
use tessera_settings::{McpMode, NotificationStyle};
use tessera_ui::integration::{
    Confirmed, IntegrationError, IntegrationHandle, IntegrationKind, IntegrationOutcome,
    IntegrationProvider, IntegrationState, IntegrationStatus,
};
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::integration;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::shell::shell;
use tessera_ui::preferences::pages::spacing;
use tessera_ui::preferences::{
    ChangeFailure, Margins, McpListenerState, McpToolRow, PreferencesChange, PreferencesModel,
};
use tessera_ui::toolkit::component::{Level, NodeKind, NodeState, PreviewSpacing, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Frame, Size, Viewport, solve};
use tessera_ui::toolkit::names::Text;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{IntegrationStrip, McpSectionState, SettingsRequest};
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui_test_support::test_support::session::Rig;

#[path = "../common/mod.rs"]
mod common;
mod mouse_link_and_sections;
mod page_goldens;
mod support;

use support::*;
