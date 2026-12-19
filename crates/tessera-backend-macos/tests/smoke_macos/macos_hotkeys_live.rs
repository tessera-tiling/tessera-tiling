// SPDX-License-Identifier: GPL-3.0-or-later
//! Real Carbon `RegisterEventHotKey` smoke: registers and releases a harmless chord.
//!
//! Needs no TCC grant and no window server interaction beyond the hotkey registry, but it does
//! talk to the real OS, so it is ignored by default:
//! `cargo test -p tessera-backend-macos --test smoke_macos -- --ignored`.
//! A press cannot be observed here (delivery needs the AppKit main run loop and a human or
//! `CGEventPost`, which would need Accessibility); that part is a host smoke.
#![cfg(target_os = "macos")]

use std::sync::Arc;

use tessera_backend::facets::{BindingOwner, KeyChord};
use tessera_backend::facets::{
    GlobalHotkeyRegister, GlobalHotkeyUnregister, KeyBinding, Modifiers, ShortcutAction,
};
use tessera_backend::operation::OperationResult;
use tessera_backend_macos::MacOsAxSession;
use tessera_backend_macos::client::SystemAxClient;
use tessera_backend_macos::hotkeys::{HotkeyError, carbon_chord};

/// Control+Option+Shift+Command+F19: no real keyboard has the key, so nothing can fire it.
fn harmless() -> KeyChord {
    KeyChord {
        key: "f19".to_owned(),
        modifiers: Modifiers {
            control: true,
            alt: true,
            shift: true,
            super_key: true,
        },
    }
}

#[test]
#[ignore = "talks to the real Carbon hotkey registry; run: cargo test -p tessera-backend-macos --test smoke_macos -- --ignored"]
fn a_real_chord_registers_collides_with_itself_and_releases() {
    use tessera_backend_macos::AxClient;
    let client = SystemAxClient::new();
    assert!(client.supports_hotkeys());
    let (code, mods) = carbon_chord(&harmless(), None).expect("chord resolves");

    let first = client
        .register_hotkey(code, mods, Arc::new(|| {}))
        .expect("the OS takes a free chord");
    assert!(
        matches!(
            client.register_hotkey(code, mods, Arc::new(|| {})),
            Err(HotkeyError::Taken)
        ),
        "the same process cannot take a chord twice"
    );
    drop(first);
    drop(
        client
            .register_hotkey(code, mods, Arc::new(|| {}))
            .expect("a released chord is free again"),
    );
}

#[test]
#[ignore = "talks to the real Carbon hotkey registry; run: cargo test -p tessera-backend-macos --test smoke_macos -- --ignored"]
fn the_session_facet_registers_and_unregisters_through_carbon() {
    let session = MacOsAxSession::new(Arc::new(SystemAxClient::new()));
    let binding = KeyBinding {
        chord: harmless(),
        action: ShortcutAction::FocusClockwise,
    };
    let duplicate = KeyBinding {
        chord: harmless(),
        action: ShortcutAction::SwapMain,
    };
    let Ok(OperationResult::Applied { observed, .. }) =
        session.register(&[binding.clone(), duplicate])
    else {
        panic!("register must apply");
    };
    assert!(observed.is_executed());
    let [only] = observed.collisions() else {
        panic!("{observed:?}");
    };
    assert_eq!(only.owner, BindingOwner::Duplicate);

    let Ok(OperationResult::Applied { observed, .. }) = session.unregister() else {
        panic!("unregister must apply");
    };
    assert!(observed.is_executed());
    // Freed for real: the chord registers again.
    let Ok(OperationResult::Applied { observed, .. }) = session.register(&[binding]) else {
        panic!("register must apply");
    };
    assert!(observed.collisions().is_empty());
}
