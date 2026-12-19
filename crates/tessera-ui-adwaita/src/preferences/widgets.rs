// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita look of the preferences window, over GObject by
//! name.
//!
//! The crate does not link libadwaita, so its widgets have no Rust types:
//! each row is built from its GObject type name, configured through the
//! properties and signals [`ADW_CONTRACT`](crate::platform::requirements::ADW_CONTRACT)
//! names, and placed with the functions [`Adw::add`](crate::platform::loader::Adw::add) calls. The probe checked
//! every one of those names before the provider was chosen.
//!
//! The pages are libadwaita preference pages of boxed lists ([`page`](super::page)): the look gives the
//! window the frame of a page, the frame of a titled group (an `AdwPreferencesGroup`) and its
//! modal dialogs, and the rows are the peers of [`AdwFactory`](crate::peers::AdwFactory), which
//! the node tree of the core names. A listed control is the libadwaita row of its kind:
//! `AdwSwitchRow`, `AdwComboRow`, `AdwSpinRow`, `AdwEntryRow` and `AdwActionRow`. A
//! libadwaita row is only drawn as a row inside a `GtkListBox`, so a control that sits in no list
//! stays the plain GTK one, which libadwaita's stylesheet draws in the same look.
//!
//! The "Move to…" of a window row is an `AdwComboRow`, and the notice of a move is an
//! `AdwToast` of the window's `AdwToastOverlay`.
//!
//! libadwaita applies its stylesheet to the whole display of the process the
//! first time it is initialized (`gtk-theme-name` becomes `Adwaita-empty`), so
//! from then on the GTK look is drawn with it too, until Tessera restarts. The
//! HUD keeps its look: its own stylesheet sets every colour and size.

pub mod dialogs;
mod helpers;
#[cfg(test)]
mod tests;
mod walker;

pub(crate) use helpers::{
    VALUE_CLASS, fit_combo_row, is_adw, new_toast, new_widget, preferences_group, preferences_page,
};
pub(crate) use walker::find;
#[cfg(test)]
pub(crate) use walker::walk;
