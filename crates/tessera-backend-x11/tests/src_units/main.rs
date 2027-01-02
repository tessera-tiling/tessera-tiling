// SPDX-License-Identifier: GPL-3.0-or-later
//! Behaviour of the session internals against a scripted X server, split out of `src/session/`.
#![cfg(target_os = "linux")]

mod keymap_claim;
mod scripted_x;
mod session_drain;
mod session_inspect;
mod session_output_cache;
mod session_randr;
mod session_settle;
mod session_sticky;
mod unread_shortcut_list;
mod worker;
