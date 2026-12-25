// SPDX-License-Identifier: GPL-3.0-or-later
//! What the keys type in the keyboard layout in use, read from the keymap KWin gives every
//! Wayland client.

use std::fs::File;
use std::os::unix::fs::FileExt;

use tessera_backend::facets::LayoutKey;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_keyboard, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use xkbcommon::xkb;

/// The keymap text, once KWin has sent it.
#[derive(Default)]
struct Received(Option<std::io::Result<String>>);

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Received {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Keymap { fd, size, .. } = event {
            let mut text = vec![0; size as usize];
            state.0 = Some(File::from(fd).read_exact_at(&mut text, 0).map(|()| {
                String::from_utf8_lossy(&text)
                    .trim_end_matches('\0')
                    .to_owned()
            }));
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Received {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Received: ignore wl_seat::WlSeat);

/// What the keys type in layout `index` of the keymap of the running compositor. Blocks until the
/// compositor has answered.
pub(crate) fn read(index: u32) -> Result<Vec<LayoutKey>, Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Received>(&connection)?;
    let seat: wl_seat::WlSeat = globals.bind(&queue.handle(), 1..=1, ())?;
    seat.get_keyboard(&queue.handle(), ());
    let mut received = Received::default();
    queue.roundtrip(&mut received)?;
    let text = received.0.ok_or("the compositor sent no keymap")??;
    let keymap = xkb::Keymap::new_from_string(
        &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        text,
        xkb::KEYMAP_FORMAT_TEXT_V1,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .ok_or("the keymap of the compositor cannot be read")?;
    Ok(layout_keys(&keymap, index))
}

/// The keys of the main block; the ones of the number pad type the same signs from other keys.
fn layout_keys(keymap: &xkb::Keymap, index: u32) -> Vec<LayoutKey> {
    let mut keys = Vec::new();
    keymap.key_for_each(|keymap, code| {
        let symbol = |level| {
            let symbols = keymap.key_get_syms_by_level(code, index, level);
            symbols.first().copied()
        };
        let Some(plain) = symbol(0).filter(|symbol| !symbol.is_keypad_key()) else {
            return;
        };
        keys.push(LayoutKey {
            plain: typed(plain),
            // A key with one level types the same with Shift.
            shifted: typed(symbol(1).unwrap_or(plain)),
        });
    });
    keys
}

fn typed(symbol: xkb::Keysym) -> String {
    let name = xkb::keysym_get_name(symbol);
    if name.starts_with("dead_") {
        return name;
    }
    symbol
        .key_char()
        .filter(|character| !character.is_control())
        .map_or_else(String::new, String::from)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// What the keys type in `layout` of the keyboard data of the system.
    pub(crate) fn system_layout(layout: &str) -> Vec<LayoutKey> {
        let keymap = xkb::Keymap::new_from_names(
            &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            "evdev",
            "pc105",
            layout,
            "",
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .expect("the system has keyboard layouts");
        layout_keys(&keymap, 0)
    }

    #[test]
    fn a_key_has_its_characters_or_the_name_of_its_dead_key() {
        let key = |layout: &str, plain: &str| {
            system_layout(layout)
                .into_iter()
                .find(|key| key.plain == plain)
                .map(|key| key.shifted)
        };
        assert_eq!(key("us", "/").as_deref(), Some("?"), "not the number pad");
        assert_eq!(key("br", "6").as_deref(), Some("dead_diaeresis"));
        assert_eq!(key("de", "7").as_deref(), Some("/"));
        assert_eq!(key("fr", "&").as_deref(), Some("1"));
        assert_eq!(key("us", " ").as_deref(), Some(" "));
    }
}
