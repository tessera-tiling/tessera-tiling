// SPDX-License-Identifier: GPL-3.0-or-later
//! The surfaces of the Preferences window, each declared once as a tree of nodes
//! ([`crate::toolkit::component::Tree`]) that every provider library realizes.

pub mod about;
pub mod about_state;
pub mod application;
pub mod areas;
pub mod areas_state;
pub mod awaiting;
pub mod cards;
pub mod dialogs;
pub mod driver;
pub mod integration;
pub mod layouts;
pub mod layouts_state;
pub mod mouse;
pub mod nav;
pub mod notices;
pub mod page_set;
pub mod permission;
pub mod previews;
pub mod recorder;
pub mod rows;
pub mod rule_editor;
pub mod rules;
pub mod settings_state;
pub mod shell;
pub mod shell_state;
pub mod shortcuts;
pub mod spacing;
pub mod state;

pub mod unsaved;
pub mod welcome;
