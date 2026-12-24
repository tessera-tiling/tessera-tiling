// SPDX-License-Identifier: GPL-3.0-or-later
//! Send the mask from just before each transition to the guide's controller.
use super::*;
use gtk::gdk::{Key, ModifierType as Mask};
use tessera_ui::panel::Held;

#[test]
#[ignore = "live session: needs a GTK display"]
fn each_side_updates_the_band_on_the_event_itself() {
    if !crate::preferences::display_available("each_side_updates_the_band_on_the_event_itself") {
        return;
    }
    gtk::init().unwrap();
    let app = gtk::Application::new(None::<&str>, gtk::gio::ApplicationFlags::NON_UNIQUE);
    app.register(gtk::gio::Cancellable::NONE).unwrap();
    let mut guide = Guide::new(&app);
    let keys = guide
        .window
        .observe_controllers()
        .into_iter()
        .flatten()
        .find_map(|c| c.downcast::<gtk::EventControllerKey>().ok())
        .unwrap();
    let mut send = |key: Key, pressed: bool, before: Mask, expected: Held| {
        keys.emit_by_name::<bool>("modifiers", &[&before]);
        if pressed {
            keys.emit_by_name::<bool>("key-pressed", &[&key, &0_u32, &before]);
        } else {
            keys.emit_by_name::<()>("key-released", &[&key, &0_u32, &before]);
        }
        let actual = match guide.event() {
            Some(PanelEvent::Held(held)) => Some(held),
            _ => None,
        };
        assert_eq!(actual, Some(expected), "{key:?} pressed={pressed}");
    };
    let none = Held::default();
    let alt = Held { alt: true, ..none };
    for (left, right, mask, held) in [
        (
            Key::Control_L,
            Key::Control_R,
            Mask::CONTROL_MASK,
            Held { ctrl: true, ..none },
        ),
        (Key::Alt_L, Key::Alt_R, Mask::ALT_MASK, alt),
        (
            Key::Shift_L,
            Key::Shift_R,
            Mask::SHIFT_MASK,
            Held {
                shift: true,
                ..none
            },
        ),
        (
            Key::Super_L,
            Key::Super_R,
            Mask::SUPER_MASK,
            Held { meta: true, ..none },
        ),
    ] {
        for (first, second) in [(left, right), (right, left)] {
            send(first, true, Mask::empty(), held);
            send(second, true, mask, held);
            send(first, false, mask, held);
            send(second, false, mask, none);
        }
    }
    send(Key::Alt_L, true, Mask::empty(), alt);
    send(
        Key::Shift_R,
        true,
        Mask::ALT_MASK,
        Held { shift: true, ..alt },
    );
    send(Key::Shift_R, false, Mask::ALT_MASK | Mask::SHIFT_MASK, alt);
    // Alt goes down alone and comes up as Meta, because Shift is held then.
    let shift = Held {
        shift: true,
        ..none
    };
    let both = Held { alt: true, ..shift };
    send(Key::Shift_R, true, Mask::ALT_MASK, both);
    send(Key::Meta_L, false, Mask::ALT_MASK | Mask::SHIFT_MASK, shift);
    send(Key::Meta_L, true, Mask::SHIFT_MASK, both);
    send(Key::Shift_R, false, Mask::ALT_MASK | Mask::SHIFT_MASK, alt);
    send(Key::Alt_L, false, Mask::ALT_MASK, none);
    guide.close();
}
