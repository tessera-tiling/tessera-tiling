// SPDX-License-Identifier: GPL-3.0-or-later
//! The native value of every semantic name `tessera-ui` declares, one module per system.
//! Pure data over `tessera-ui`: no toolkit or OS dependency, so every host computes the
//! geometry of every system.

#![forbid(unsafe_code)]

pub mod adwaita;
#[cfg(test)]
mod control_widths;
pub mod gtk;
pub mod iced;
pub mod macos;
pub mod qt;
pub mod windows;
