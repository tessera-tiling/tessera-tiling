// SPDX-License-Identifier: GPL-3.0-or-later
//! Experimental iced provider of the neutral tree (`tessera_ui::toolkit`).
//!
//! One [`MirrorStore`] holds the resolved node of every live peer; the iced `view()`
//! reads only that store and places widgets at the frames `layout::solve` returns.
//! The factory, the translation table, the view, the input mapping, the provider,
//! the services and the HUD build on this store.
mod a11y;
mod dialogs;
pub mod factory;
mod folder;
pub mod hud;
pub mod hud_draw;
pub mod input;
#[cfg(target_os = "linux")]
mod layer;
pub mod mirror;
#[cfg(feature = "offscreen-capture")]
pub mod offscreen;
mod panel;
mod picture;
pub mod platform;
mod preferences;
// Only layer-shell (Linux) sessions spawn the window process; the type is portable and tested everywhere.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod process;
pub mod profile;
pub mod provider;
pub mod runtime;
pub mod services;
pub mod shell;
mod surface_draw;
pub mod view;
mod window_state;

pub use factory::IcedFactory;
pub use hud::IcedHud;
pub use mirror::{IcedPeer, MirrorStore};
pub use profile::IcedProfile;
pub use provider::IcedProvider;
pub use runtime::IcedRuntime;
pub use services::{IcedNotifier, IcedTray};
pub use window_state::WindowState;
