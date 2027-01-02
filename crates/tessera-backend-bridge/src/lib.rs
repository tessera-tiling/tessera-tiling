// SPDX-License-Identifier: GPL-3.0-or-later
//! Serde wire types shared by the compositor-extension bridges.
//!
//! Both bridges carry the same rectangles, window-state flags,
//! observations and mutation results on the wire, so one definition serves both.
//! `tessera-backend` stays protocol-neutral; the faults, limits and paging live here.
//!
//! This crate is the contract-side shared driver of the compositor adapters, not an adapter.
//! Dependency allow-list, enforced by `crates/tessera-backend/tests/dependency_rules.rs`:
//! it depends only on `tessera-backend`, `tessera-core` and neutral leaf crates
//! (`tessera-frame`), and only `tessera-backend-gnome`, `tessera-backend-kwin` and
//! `tessera-app` depend on it.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

mod bridge;
mod driver;
mod events;
mod hotkeys;
mod kernel_edid;
mod policy;
mod prelude;
mod session;
mod transport;
mod window_type;
mod wire;

/// An event name in a peer's handshake, outside the set of callable commands.
pub const POINTER_RESIZE_EVENT: &str = "window_resize_started";

pub use bridge::{
    BRIDGE_OPERATIONS, CommandKind, MAX_FRAME_BYTES, MAX_SNAPSHOT_PAGES, MAX_WINDOWS_PER_PAGE,
    Page, read_pages,
};
pub use driver::{BridgeSessionDriver, CompositorPlatform};
pub use events::BridgeEventRouter;
pub use hotkeys::BridgeHotkeyBook;
pub use kernel_edid::{KERNEL_PORTS, kernel_edid};
pub use policy::ExtensionPolicy;
pub use prelude::{SCRIPT_PRELUDE, render_prelude_module};
pub use session::{BridgeSessionCore, CompositorBridgeClient, bridge_event};
#[cfg(feature = "test-doubles")]
pub use transport::test_doubles::submit_and_observe_geometry;
pub use transport::{
    BridgeCommand, BridgeMutationTransport, BridgeSignal, not_applied, submit_activate_workspace,
    submit_decoration, submit_focus, submit_fullscreen, submit_maximize, submit_minimize,
    submit_move_to_workspace, submit_sticky,
};
pub use window_type::WireWindowType;
pub use wire::{
    Observation, OperationReply, WindowStateAction, WindowStateDto, WireOperationResult,
    WireParent, WireParentId, WireRect, WireScale,
};

pub use tessera_backend::gate;
