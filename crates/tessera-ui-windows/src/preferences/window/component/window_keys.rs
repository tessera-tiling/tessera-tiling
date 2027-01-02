// SPDX-License-Identifier: GPL-3.0-or-later
//! The keys that the window takes before the control with the keyboard.

use super::shell_chord::key_event;
use super::*;
use crate::peers::tree::order_key;
use crate::preferences::window::settings_undo;
use tessera_ui::preferences::navigation::starts_search;
use tessera_ui::toolkit::recorder::KeyCaptureTranslator as _;
use tessera_ui_platform_windows::Win32KeyCaptureTranslator;

impl PreferencesWindow {
    pub(super) fn window_keys(&self, context: &ViewContext<Self>) -> RoutedCallback<KeyEventInfo> {
        let editing = self.field_focus;
        let recording = self
            .app
            .page_tree()
            .as_ref()
            .and_then(recording_recorder)
            .is_some();
        let asks = self.app.has_modal();
        let app = Rc::clone(&self.app);
        let sender = context.sender();
        RoutedCallback::new(move |info: KeyEventInfo| {
            if settings_undo(
                info.key.0,
                info.modifiers == InputModifiers::CONTROL,
                editing,
                recording,
            ) {
                sender.send(Message::Undo)
            } else if let Some(arrow) = order_key(info)
                && let Some(row) = app.row_under_way()
            {
                // The keyboard can be outside the list until the moved row has it again.
                sender.send(Message::Order(row, arrow))
            } else if Win32KeyCaptureTranslator
                .translate(&key_event(&info, true))
                .is_some_and(|stroke| starts_search(Design::Windows, &stroke, recording, asks))
            {
                sender.send(Message::FocusSearch)
            } else {
                false
            }
        })
    }
}
