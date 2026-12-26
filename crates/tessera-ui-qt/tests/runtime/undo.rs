// SPDX-License-Identifier: GPL-3.0-or-later
//! Undo of a setting (`tessera_app_test_support::undo_live`): the Qt window over the real session,
//! with two windows of the test on XWayland.

use std::rc::Rc;

use tessera_app_test_support::harness::kwin_live::reload_kwin_script;
use tessera_app_test_support::undo_live::{
    Desk, GapPage, undo_moves_the_windows_back, x11_windows,
};
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui_qt::QtRuntime;

const SLIDER: &str = "settings-row-tiling.gap-slider";
pub(super) const UNDO: &str = "toast-undo";

/// The controls of the Qt window, by their object names.
pub(super) struct QtPage(pub(super) Rc<QtRuntime>);

impl QtPage {
    pub(super) fn text(&self, object: &str, property: &str) -> Option<String> {
        self.0.preferences_window()?.text_of(object, property)
    }

    fn emit(&self, object: &str, signal: &str) -> bool {
        self.0
            .preferences_window()
            .is_some_and(|window| window.emit(object, signal))
    }
}

impl GapPage for QtPage {
    fn set_gap(&self, pixels: u32) -> bool {
        self.text(SLIDER, "enabled").as_deref() == Some("true")
            && self
                .0
                .preferences_window()
                .is_some_and(|window| window.set_text(SLIDER, "value", &pixels.to_string()))
            && self.emit(SLIDER, "moved")
    }

    fn shown_gap(&self) -> Option<u32> {
        let value: f64 = self.text(SLIDER, "value")?.parse().ok()?;
        Some(value.round() as u32)
    }

    fn offers_undo(&self) -> bool {
        self.text(UNDO, "visible").as_deref() == Some("true")
    }

    fn focus_undo(&self) -> bool {
        self.emit(UNDO, "forceActiveFocus")
    }

    fn press_undo(&self) -> bool {
        self.emit(UNDO, "clicked")
    }
}

crate::support::qt_tests! {
    fn kde_undo_of_the_gap_moves_the_windows_back() {
        reload_kwin_script();
        let frames = x11_windows().expect("two XWayland windows");
        let runtime = Rc::new(
            QtRuntime::new("en", SchemeChoice::System)
                .unwrap_or_else(|reason| panic!("Qt did not start: {reason:?}")),
        );
        let page = QtPage(Rc::clone(&runtime));
        let desk = Desk::live().expect("the KDE Plasma session");
        assert_eq!(undo_moves_the_windows_back(runtime, &desk, page, frames), Ok(()));
    }
}
