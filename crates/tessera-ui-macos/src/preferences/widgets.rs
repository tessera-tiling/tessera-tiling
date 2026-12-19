// SPDX-License-Identifier: GPL-3.0-or-later
//! The native controls of the preferences and consent windows, as `objc2-app-kit`
//! objects: labels, push buttons, checkboxes, pop-ups, text boxes, plain views and
//! windows, plus the anchor-based placement that stacks them in a column.
//!
//! A control is built here and wired to a Rust closure: the target/action
//! class [`PrefsAction`] (buttons, checkboxes, pop-ups) and the text field
//! delegate [`PrefsFieldDelegate`] (commit when editing ends). `NSControl` and
//! `NSWindow` hold their target and delegate weakly, so [`Wired`] and [`Window`]
//! keep them alive next to the control; dropping the control drops them.
//!
//! Every function takes the [`objc2::MainThreadMarker`] AppKit demands and uses only public
//! AppKit API.
//!
//! One module per responsibility; this root only names them, so callers keep one path.
//! - `controls`: labels, buttons, switches, pop-ups and text boxes
//! - `search`: the search box
//! - `sidebar`: the source list
//! - `surface`: page and card colors, the card and the panel
//! - `layout`: anchor-based placement
//! - `window`: the windows, their title-bar strip, focus and accessibility setters

#[cfg(target_os = "macos")]
pub(crate) mod column;
#[cfg(target_os = "macos")]
mod controls;
mod focus_ring;
#[cfg(target_os = "macos")]
pub(crate) mod fold;
#[cfg(target_os = "macos")]
mod layout;
#[cfg(target_os = "macos")]
pub(crate) mod motion;
pub mod rows;
#[cfg(target_os = "macos")]
pub(crate) mod scroll;
#[cfg(target_os = "macos")]
mod search;
#[cfg(target_os = "macos")]
mod sidebar;
#[cfg(target_os = "macos")]
pub(crate) mod stack;
#[cfg(target_os = "macos")]
mod surface;
#[cfg(target_os = "macos")]
mod window;

#[cfg(target_os = "macos")]
pub use controls::*;
#[cfg(target_os = "macos")]
pub use layout::*;
#[cfg(target_os = "macos")]
pub use search::*;
#[cfg(target_os = "macos")]
pub use sidebar::*;
#[cfg(target_os = "macos")]
pub use surface::*;
#[cfg(target_os = "macos")]
pub use window::*;
