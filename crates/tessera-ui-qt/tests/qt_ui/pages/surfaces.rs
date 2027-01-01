// SPDX-License-Identifier: GPL-3.0-or-later
//! The surfaces of the Preferences window as painted: the sidebar and the cards of the Areas and
//! Layouts pages stand on the view surface of the colour scheme, apart from the window behind them.

use super::areas_common::{model, windows};
use crate::support;
use crate::support::fixtures::{AppliedScheme, OpenWindow, Probe, painted};
use tessera_ui::SectionId;

crate::support::qt_tests! {
    fn the_sidebar_and_the_cards_are_painted_apart_from_the_window() {
        for dark in [false, true] {
            let _scheme = AppliedScheme::new(dark);
            let open = OpenWindow::builder().locale("en").model(model()).windows(windows()).open();
            open.show(SectionId::Session);
            support::settle();
            let window = open.text("preferences", "color");
            for surface in ["sidebar", "areas-card-0", "areas-card-1"] {
                assert_ne!(painted(&open, surface), window, "{surface}, dark = {dark}");
            }
            open.show(SectionId::Layouts);
            support::settle();
            let view = painted(&open, "sidebar");
            assert_eq!(painted(&open, "layouts-detail"), view, "the detail card, dark = {dark}");
        }
    }
}
