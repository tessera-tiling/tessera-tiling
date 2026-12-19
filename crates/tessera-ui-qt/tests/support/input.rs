// SPDX-License-Identifier: GPL-3.0-or-later
//! Real input on a Wayland session, from the injector the session ships.

/// A real key press from the session's injector (`ydotool`), which gives the focused Wayland
/// window the input serial a clipboard write needs; whether the injector sent it.
pub fn inject_serial() -> bool {
    let sent = std::process::Command::new("ydotool")
        .args(["key", "42:1", "42:0"])
        .status()
        .is_ok_and(|status| status.success());
    super::settle();
    sent
}
