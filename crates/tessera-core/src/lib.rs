// SPDX-License-Identifier: GPL-3.0-or-later
//! Protocol-neutral tiling policy for Tessera.
//!
//! This crate must not depend on GTK, X11, or any configuration or process
//! transport type. Geometry is represented in screen-root coordinates and
//! every public operation rejects invalid or empty results explicitly.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![forbid(unsafe_code)]

pub mod actions;
pub mod backoff;
pub mod capabilities;
pub mod commands;
pub mod conciliation;
pub mod error;
pub mod footprint;
pub mod gate;
pub mod geometry;
pub mod geometry_policy;
pub mod handle;
pub mod inspection;
pub mod layout;
pub mod mcp;
pub mod model;
pub mod natural_size;
pub mod observed;
pub mod ops;
pub mod overflow;
pub mod own_processes;
pub mod process_folders;
pub mod profiles;
pub mod resync;
pub mod rules;
pub mod saved_session;
pub mod shell;
pub mod sync;
pub mod text;
pub mod timing;
pub mod window;
pub mod window_limit;
pub mod workspace;

pub use commands::{Command, CoreError, Effect, apply_command, apply_layout_preset};
pub use geometry::CardinalDirection;
pub use handle::SessionEpoch;
pub use layout::{SmartGapsMode, apply_ceilings, apply_floors, compute_layout_with_floors};
pub use model::{
    ApplicationIdentity, ArrangementMode, DisplayId, FocusHistory, IdentityField, LayoutMemory,
    LayoutPreset, OutputId, OutputKey, OutputLayout, OutputOrderKey, Policy, PresetStore,
    RememberedLayout, RuleSelector, Session, TilingScope, WindowRole, WorkspaceId,
    WorkspaceLayouts,
};
pub use observed::{
    Intent, ObsSeq, ObservedChange, ObservedDelta, ObservedSnapshot, ObservedWindow, Output,
    OutputProvenance, PhysicalSize, PhysicalUnknown, SessionIntent, Window, WindowIdentity,
    WindowIntent, WindowIntentKind, WindowMembership, WorkAreaSource, Workspace,
};
pub use overflow::{LearnedMaximum, LearnedMinimum, OverflowPolicy, floors_fit, holds_another};
pub use rules::{
    DestinationMonitor, DestinationWorkspace, FloatReason, RuleDestination, StableMonitor,
    WindowRule, WindowRuleSet, WorkspaceRule, should_float, workspace_destination_for,
    workspace_ref_for, workspace_rule_for,
};
pub use window_limit::{window_limit_range, windows_to_minimize, windows_to_minimize_for_output};
pub use workspace::{WorkspaceRef, WorkspaceScope};
