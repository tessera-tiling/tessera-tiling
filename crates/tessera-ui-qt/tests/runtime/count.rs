// SPDX-License-Identifier: GPL-3.0-or-later
//! The number of main windows (`tessera_app_test_support::count_live`) in the Qt window under
//! KWin's own pointer, over the real session with two windows of the test on XWayland.

use std::rc::Rc;

use tessera_app_test_support::count_live::{CountPage, End, count_moves_the_windows};
use tessera_app_test_support::harness::kwin_live::reload_kwin_script;
use tessera_app_test_support::undo_input::KwinPointer;
use tessera_app_test_support::undo_live::{Desk, x11_windows};
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui_qt::QtRuntime;

use super::undo::QtPage;

const COUNT: &str = "layout-knob-session.main-pane-count";
/// `Qt::Key` and `Qt::ControlModifier` values.
const KEY_A: i32 = 0x41;
const KEY_0: i32 = 0x30;
const KEY_TAB: i32 = 0x0100_0001;
const KEY_RETURN: i32 = 0x0100_0004;
const CONTROL: i32 = 0x0400_0000;

struct QtCount {
    page: QtPage,
    pointer: KwinPointer,
}

impl QtCount {
    /// Clicks the middle of the item `object`; scrolls the page first when it is below the edge.
    fn click(&mut self, object: &str, origin: Option<(i32, i32)>) -> bool {
        let Some(window) = self.page.0.preferences_window() else {
            return false;
        };
        let (Some((left, top)), Some([x, y, width, height])) = (origin, window.item_rect(object))
        else {
            return false;
        };
        let (x, y) = (x + width / 2.0, y + height / 2.0);
        let bottom = self
            .page
            .text("", "height")
            .and_then(|height| height.parse().ok());
        if bottom.is_some_and(|bottom: f64| y >= bottom) {
            window.scroll_to_end();
            return false;
        }
        self.pointer
            .click_at(left + x.round() as i32, top + y.round() as i32);
        true
    }
}

impl CountPage for QtCount {
    fn shown_count(&self) -> Option<u32> {
        self.page.text(COUNT, "value")?.parse().ok()
    }

    fn press(&mut self, more: bool, origin: Option<(i32, i32)>) -> bool {
        let part = if more { "plus" } else { "minus" };
        self.click(&format!("{COUNT}-{part}"), origin)
    }

    fn has_box(&self) -> bool {
        self.page.text(COUNT, "editable").as_deref() == Some("true")
    }

    fn type_in(&mut self, count: u32, end: End, origin: Option<(i32, i32)>) -> bool {
        if self.page.text(COUNT, "activeFocus").as_deref() != Some("true") {
            // The next look types, once the click has given the box the focus.
            self.click(COUNT, origin);
            return false;
        }
        let digit = i32::try_from(count).expect("one digit");
        let last = match end {
            End::Return => Some((KEY_RETURN, "\r")),
            End::Leave => Some((KEY_TAB, "\t")),
            End::Open => None,
        };
        self.page.0.preferences_window().is_some_and(|window| {
            window.type_key(KEY_A, CONTROL, "")
                && window.type_key(KEY_0 + digit, 0, &count.to_string())
                && last.is_none_or(|(key, text)| window.type_key(key, 0, text))
        })
    }
}

crate::support::qt_tests! {
    fn kde_count_moves_the_windows() {
        reload_kwin_script();
        let frames = x11_windows().expect("two XWayland windows");
        let runtime = Rc::new(
            QtRuntime::new("en", SchemeChoice::System)
                .unwrap_or_else(|reason| panic!("Qt did not start: {reason:?}")),
        );
        let page = QtCount {
            page: QtPage(Rc::clone(&runtime)),
            pointer: KwinPointer::start(),
        };
        let desk = Desk::live().expect("KDE Plasma session");
        assert_eq!(count_moves_the_windows("KDE Plasma (Qt)", runtime, &desk, page, frames), Ok(()));
    }
}
