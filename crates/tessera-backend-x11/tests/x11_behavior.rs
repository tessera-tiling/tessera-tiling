// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Hermetic X11 adapter behavior: policy, codecs, EWMH decoding and inventory logic (no X server).

mod common;

#[path = "debug_inspection.rs"]
mod debug_inspection;
#[path = "decorations_codec.rs"]
mod decorations_codec;
#[path = "ewmh_dispatch.rs"]
mod ewmh_dispatch;
#[path = "ewmh_snapshot.rs"]
mod ewmh_snapshot;
#[path = "ewmh_struts.rs"]
mod ewmh_struts;
#[path = "inventory_reconciliation.rs"]
mod inventory_reconciliation;
#[path = "keyboard_chords.rs"]
mod keyboard_chords;
#[path = "manageable_windows.rs"]
mod manageable_windows;
#[path = "pointer_warp.rs"]
mod pointer_warp;
#[path = "randr_behavior.rs"]
mod randr_behavior;
#[path = "window_lifecycle.rs"]
mod window_lifecycle;
#[path = "xfwm4_factory_contract.rs"]
mod xfwm4_factory_contract;
