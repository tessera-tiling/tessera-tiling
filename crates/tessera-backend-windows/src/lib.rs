// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows User32, DWM, and IVirtualDesktopManager adapter for Tessera.
//!
//! Provides a documented Win32 window management implementation over a clean
//! `Win32Client` trait seam. Designed to compile across all targets (Linux and Windows),
//! with raw Win32 system calls gated under `#[cfg(windows)]`.
//!
//! Architectural invariants enforced:
//! * Never elevates Tessera; UIPI access-denied errors (`ERROR_ACCESS_DENIED`) immediately
//!   yield `OperationResult::Denied` with `DiagnosticCode::PermissionRequired` and zero bypass/retry/injection.
//! * Respects foreground policy; focus transfer is verified by reread of `GetForegroundWindow`.
//! * Never touches private/undocumented COM IIDs: `WorkspaceEnumeration` and `WorkspaceActivation`
//!   are not served: the session returns `None` for both facets.
//! * `WindowWorkspaceMove` is not offered: `IVirtualDesktopManager::MoveWindowToDesktop` only moves
//!   windows of the calling process, so it would fail for every window Tessera manages. The active
//!   workspace is the virtual desktop (`GetWindowDesktopId`) of the foreground window.
//! * A window that stopped answering messages (`IsHungAppWindow`) is refused with
//!   `DiagnosticCode::RequestFailed` instead of blocking the UI thread in `SetWindowPos`/`ShowWindow`.
//! * Compensates for invisible drop-shadow borders (`DWMWA_EXTENDED_FRAME_BOUNDS`) and per-monitor
//!   DPI scaling, placing a window a second time when a cross-DPI move changed the borders.
//!
//! `unsafe` is denied everywhere except `system` (Windows only), the real `Win32Client`.
#![deny(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

pub mod adapter;
pub mod client;
pub mod contracts;
pub mod eligibility;
pub mod error;
#[doc(hidden)]
pub mod events;
#[cfg(feature = "test-doubles")]
pub mod fake;
pub(crate) mod hotkeys;
pub(crate) mod pick;
pub(crate) mod pump;
pub mod session;
#[cfg(windows)]
pub mod system;
pub mod types;

pub use adapter::WindowsUser32Factory;
pub use client::Win32Client;
pub use eligibility::WindowTraits;
pub use error::Win32CallError;
pub use session::WindowsUser32Session;
#[cfg(windows)]
pub use system::SystemWin32Client;
pub use types::{
    DesktopGuid, Hwnd, MonitorInfoRecord, RawRect, ShowState, Win32WindowRecord, WinEvent,
};
