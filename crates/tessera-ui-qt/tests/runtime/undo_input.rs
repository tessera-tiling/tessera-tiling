// SPDX-License-Identifier: GPL-3.0-or-later
//! Live KWin input in one fresh Qt application per check.

use std::rc::Rc;

use tessera_app_test_support::harness::kwin_live::reload_kwin_script;
use tessera_app_test_support::undo_input::{Check, InputPage, KwinPointer, check_input};
use tessera_app_test_support::undo_live::{Desk, x11_windows};
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui_qt::QtRuntime;

use super::undo::{QtPage, UNDO};

impl InputPage for QtPage {
    type Pointer = KwinPointer;

    fn move_to_undo(&self, pointer: &mut KwinPointer, origin: Option<(i32, i32)>) -> bool {
        let Some((left, top)) = origin else {
            return false;
        };
        let Some([x, y, width, height]) =
            self.0.preferences_window().and_then(|w| w.item_rect(UNDO))
        else {
            return false;
        };
        pointer.move_to(
            left + (x + width / 2.0).round() as i32,
            top + (y + height / 2.0).round() as i32,
        );
        true
    }

    fn hovering_without_focus(&self) -> bool {
        self.text(UNDO, "hovered").as_deref() == Some("true")
            && self.text(UNDO, "activeFocus").as_deref() == Some("false")
    }

    fn ctrl_z(&self) {
        // Qt::Key_Z with Qt::ControlModifier, routed through the window's focus item.
        assert!(self.0.preferences_window().is_some_and(|w| w.press_key(
            "",
            0x5a,
            0x0400_0000,
            "z"
        )));
    }
}

fn run(check: Check<KwinPointer>) {
    reload_kwin_script();
    let frames = x11_windows().expect("two XWayland windows");
    let runtime = Rc::new(
        QtRuntime::new("en", SchemeChoice::System)
            .unwrap_or_else(|reason| panic!("Qt did not start: {reason:?}")),
    );
    let page = QtPage(Rc::clone(&runtime));
    let desk = Desk::live().expect("KDE Plasma session");
    assert_eq!(check_input(runtime, &desk, page, check, frames), Ok(()));
}

crate::support::qt_tests! {
    fn kde_pointer_holds_undo() { run(Check::Hover(KwinPointer::start())); }
    fn kde_two_undo_keys() { run(Check::Keys); }
}
