// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless coverage of every core command and application mode.
//!
//! A recording fake backend (registered through `BackendRegistry`) stands in
//! for Xfwm4, so the whole path — action id → reducer → effect executor →
//! backend facets — runs without an X server, a D-Bus session, or GTK.

use std::sync::Arc;
use std::time::Duration;

use tessera_app::wiring::App;
use tessera_app::{CliMode, StartupMode, message_ids, parse_args};
use tessera_backend::{
    BackendEvent, BindingOwner, GeometryOutcome, GeometryStatus, KeyBinding, KeyChord, Modifiers,
    ShortcutAction, Snapshot, WindowId,
};
use tessera_backend::{InspectionRequest, InspectionScope};
use tessera_core::WorkspaceId;
use tessera_core::commands::{ScreenTarget, THROWN_WINDOW_RETURN_DELAY, WorkspaceTarget};
use tessera_core::geometry::Rect;
use tessera_core::{ArrangementMode, Command, TilingScope};
use tessera_ui::preferences::{PreferencesChange, ShortcutAction as UiShortcutAction};

use common::*;
use tessera_app_test_support::harness as common;

mod custom_layout_port;
mod mcp_listener_port;
mod output_layouts;
mod pro_gate;
mod shortcuts;
mod startup_reload;
mod unsaved_commands;
mod window_session_answers;
mod window_sessions;
mod workspaces;
