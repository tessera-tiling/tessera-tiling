// SPDX-License-Identifier: GPL-3.0-or-later
//! The neutral node model of every surface: a tree of nodes with stable ids that
//! each provider library realizes. Pure data; it names no toolkit and holds no platform branch.

pub mod app_glyph;
pub mod appearance;
mod chrome_tokens;
pub mod component;
pub mod design_values;
pub mod diff;
pub mod drawn;
pub mod emphasis;
pub mod event;
pub mod factory;
pub mod focus_ring;
pub mod fold;
pub mod hud;
pub mod id;
pub mod input;
pub mod layout;
pub mod names;
pub mod native_exceptions;
pub mod paint;
pub mod peers;
pub mod profile;
pub mod realize;
pub mod recorder;
pub mod reference;
pub mod tray;
