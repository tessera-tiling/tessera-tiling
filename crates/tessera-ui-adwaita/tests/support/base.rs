// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK crate's test support: one definition of the main-loop pumping and the widget
//! walkers. Every libadwaita test binary has it; the rest of the support is per need, and a
//! binary's facade (`support/<binary>.rs`) names the modules it uses.

#[allow(unused_imports)]
pub use tessera_ui_linux_test_support::gtk::*;
