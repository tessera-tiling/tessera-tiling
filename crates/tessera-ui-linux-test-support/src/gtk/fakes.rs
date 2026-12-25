// SPDX-License-Identifier: GPL-3.0-or-later
//! Test doubles and probes of the HUD.

use std::cell::{Cell, RefCell};

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice, HudSurface};
use tessera_ui::preferences::{ClickPickOutcome, WindowPicker};
use tessera_ui_gtk_toolkit::GtkHud;

/// The callback a started pick waits with.
pub type Done = Box<dyn FnOnce(ClickPickOutcome)>;

/// A picker the test ends by hand: it keeps the callback of each pick.
///
/// Pattern: none; a test double.
#[derive(Default)]
pub struct ScriptedPicker {
    pub begun: Cell<usize>,
    pub cancelled: Cell<usize>,
    pub waiting: RefCell<Option<Done>>,
    pub refuse: RefCell<Option<String>>,
}

impl WindowPicker for ScriptedPicker {
    fn begin(&self, done: Done) -> Result<(), tessera_ui::PickStartError> {
        if let Some(message) = self.refuse.borrow().clone() {
            return Err(tessera_ui::PickStartError::Failed(message));
        }
        self.begun.set(self.begun.get() + 1);
        *self.waiting.borrow_mut() = Some(done);
        Ok(())
    }

    fn cancel(&self) {
        self.cancelled.set(self.cancelled.get() + 1);
    }
}

impl ScriptedPicker {
    pub fn finish(&self, outcome: ClickPickOutcome) {
        let done = self.waiting.borrow_mut().take().expect("a pick is waiting");
        done(outcome);
    }
}

/// The primary label: the title on top of the card's text, in the overlay that draws its sign.
pub fn hud_label(hud: &GtkHud) -> gtk4::Label {
    hud_lines(hud)
        .first_child()
        .and_downcast::<gtk4::Overlay>()
        .expect("the text starts with the title and the room of its sign")
        .child()
        .and_downcast::<gtk4::Label>()
        .expect("the overlay holds the title")
}

/// The line under the title, when the card has one.
pub fn hud_detail(hud: &GtkHud) -> Option<gtk4::Label> {
    hud_lines(hud)
        .first_child()
        .and_then(|title| title.next_sibling())
        .and_downcast()
}

/// The card, under the badge that stands over its edge.
pub fn hud_card(hud: &GtkHud) -> gtk4::Box {
    hud.window()
        .child()
        .and_downcast::<gtk4::Overlay>()
        .expect("the HUD window holds the card and its badge")
        .child()
        .and_downcast::<gtk4::Box>()
        .expect("the overlay holds the card")
}

/// The text of the card, its last child.
fn hud_lines(hud: &GtkHud) -> gtk4::Box {
    hud_card(hud)
        .last_child()
        .and_downcast::<gtk4::Box>()
        .expect("the card ends with its text")
}

/// Shows the plain notice `text`: a finished string that names no layout, as an error does.
pub fn show_text(hud: &GtkHud, text: &str) {
    hud.show(&Hud::tree(&HudNotice::told(
        tessera_ui::toolkit::component::Level::Info,
        text.to_owned(),
    )));
}

/// Shows the card of `layout` with `place` under its name, worded in English.
pub fn show_card(hud: &GtkHud, layout: LayoutId, place: &str) {
    let card = HudNotice::layout_card(layout, Some(place), None, &Localizer::with_locale("en"));
    hud.show(&Hud::tree(&card));
}
