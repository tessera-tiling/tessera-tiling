// SPDX-License-Identifier: GPL-3.0-or-later
//! The press on a notice card of GTK.

use super::*;

/// Activate the named native control in the realized card.
pub fn assert_notice_press(hud: &LiveHud) {
    use tessera_ui::HudSurface;
    hud.hud.set_timeout(std::time::Duration::from_secs(8));
    fn find(widget: &gtk4::Widget, label: &str) -> Option<gtk4::Button> {
        if let Some(button) = widget.downcast_ref::<gtk4::Button>()
            && button.label().as_deref() == Some(label)
        {
            return Some(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            if let Some(button) = find(&widget, label) {
                return Some(button);
            }
            child = widget.next_sibling();
        }
        None
    }
    let editor = gtk4::Window::new();
    editor.present();
    assert!(wait_until_within(std::time::Duration::from_secs(3), || {
        editor.is_active()
    }));
    let press = |label: &str| {
        find(&hud.card().expect("card"), label)
            .expect("native button")
            .emit_clicked()
    };
    tessera_ui_test_support::conformance::assert_notice_press(
        &hud.hud,
        || {
            settle_layout();
            assert!(editor.is_active(), "the card took focus from the editor");
        },
        press,
        || hud.hud.window().is_visible(),
    );
    editor.close();
}
