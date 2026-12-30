// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The AppKit realizer of the neutral node model: [`AppKitFactory`] makes one
//! native peer per node, and a peer keeps what the tree cannot hold (focus, scroll, an open
//! sheet) while the realizer updates, moves and removes it.
//!
//! The factory chooses the native control of each kind with `AppKitProfile` and nothing
//! else: structure, order, alignment and spacing names come in the node, and
//! `AppKitTable` turns a name into points (Apple HIG). Containers are `NSStackView`s built
//! from the node's `ContainerHint`; the pages of the sidebar are the rows of an `NSTableView`.
//! The HUD card is a stack in a panel (`HudWindow`); the status item and the notifier are the
//! backends this crate already has (`NativeStatusBarBackend`, `UserNotificationCenterBackend`).

use std::rc::Rc;

use tessera_ui::preferences::pages::state::Escape;

mod add_row;
mod apply;
mod band;
mod board;
mod card;
mod chip;
mod choice;
mod containers;
mod controls;
mod dispatch;
mod face;
mod factory;
mod helpers;
mod hud;
pub(crate) mod native;
mod number;
mod peer;
pub(crate) mod picture;
mod pill;
pub(crate) mod place;
mod query;
mod recorder;
mod roles;
mod search;
mod segmented;
pub use segmented::segment_colors;
mod sidebar;
mod switch;
pub(crate) mod symbol;
mod target;
mod text;
mod tray;
mod window;

/// What Escape in the text box of a node does: the box sends the one neutral Escape to the page
/// and the page answers what it dropped; `Pass` means it held nothing, and the box's window
/// closes.
pub type EscapeHook = Rc<dyn Fn() -> Escape>;

pub(crate) use chip::key_fill;
pub(crate) use chip::{nav_badge, pill_surface};
pub(crate) use controls::accent_rgb;
pub use controls::{accent_color, system_accent_rgb};
pub use factory::AppKitFactory;
/// The colour a [`tessera_ui::toolkit::names::ColorSpec`] draws.
pub use helpers::spec_color;
pub(crate) use helpers::{dynamic_spec_color, give_way, search_section_color, system_color};
pub use native::PeerRecord;
pub use peer::AppKitPeer;
/// The icon the factory draws for the application's own mark.
pub(crate) use picture::tessera_icon;
pub use picture::tessera_icon_for_native_test;
/// The focus primitive on the answer path, for tests.
pub use query::focus_in_for_test;
pub(crate) use query::{editable_field, focus_in, owner_area, visible_area};
/// Starts the capture of the recorder inside a view, as the sheet does.
pub use recorder::{begin_capture, is_capturing};
pub(crate) use text::tag_ink;

/// Whether `view` is a row a list holds edge to edge: one the reader picks, or the row that adds one.
pub(crate) fn is_list_row(view: &objc2_app_kit::NSView) -> bool {
    view.downcast_ref::<board::TurningStack>().is_some()
        || view.downcast_ref::<add_row::AddRowButton>().is_some()
}

/// Whether `view` is a button filled with the accent.
pub(crate) fn is_main_action(view: &objc2_app_kit::NSView) -> bool {
    view.downcast_ref::<face::FaceButton>()
        .is_some_and(face::FaceButton::is_main_action)
}
