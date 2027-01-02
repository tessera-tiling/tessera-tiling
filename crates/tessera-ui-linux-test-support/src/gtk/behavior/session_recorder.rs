// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use gtk4::gdk::{Key, ModifierType};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui::toolkit::realize::Placement;
use tessera_ui_test_support::conformance::session_recorder::{
    Gesture, SessionRow, assert_session_recorder,
};

impl LiveRecorder {
    pub fn contributed_row(&self) {
        let row = Rc::new(std::cell::RefCell::new(SessionRow::default()));
        let receiver = Rc::clone(&row);
        let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
        let mut peers = self.look.realizer(
            &self.app,
            Rc::clone(&localizer),
            Rc::new(move |event| {
                if let UiEvent::Control { node, input } = event {
                    receiver.borrow_mut().receive(&node, input);
                }
            }),
        );
        let tree = Tree::new(row.borrow().node()).unwrap();
        peers
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .unwrap();
        let widget = peers
            .control(&SessionRow::id())
            .or_else(|| peers.native(&SessionRow::id()))
            .unwrap();
        let button = super::super::find_typed::<gtk4::Button>(&widget)
            .or(widget.downcast().ok())
            .unwrap();
        assert_session_recorder(|gesture| {
            match gesture {
                Gesture::Draw => assert!(button.is_visible()),
                Gesture::Press => button.emit_clicked(),
                Gesture::ControlAltK => {
                    assert!(
                        super::super::press_key(
                            &button,
                            Key::k,
                            ModifierType::CONTROL_MASK | ModifierType::ALT_MASK
                        ) > 0
                    );
                }
                Gesture::Escape => {
                    // Escape propagates to the page after the peer stops listening.
                    assert_eq!(
                        super::super::press_key(&button, Key::Escape, ModifierType::empty()),
                        0
                    );
                }
            }
            (button.has_css_class("recording"), row.borrow().observed().1)
        });
    }
}
