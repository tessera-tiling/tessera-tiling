// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The accent colour of the platform theme in force, as red, green and blue.
pub fn highlight() -> (u8, u8, u8) {
    on_app_thread();
    // SAFETY: the application exists on this thread.
    let [_, red, green, blue] = unsafe { tessera_qt_highlight() }.to_be_bytes();
    (red, green, blue)
}

/// The window face the platform theme publishes, as red, green and blue.
pub fn window_background() -> (u8, u8, u8) {
    on_app_thread();
    // SAFETY: the application exists on this thread.
    let [_, red, green, blue] = unsafe { tessera_qt_window_background() }.to_be_bytes();
    (red, green, blue)
}

/// Publishes `(red, green, blue)` as the window face of the application palette, as the
/// platform theme does when it switches schemes.
pub fn set_window_background((red, green, blue): (u8, u8, u8)) {
    on_app_thread();
    let value = c_int::from(red) << 16 | c_int::from(green) << 8 | c_int::from(blue);
    // SAFETY: as `set_highlight`.
    unsafe { tessera_qt_set_window_background(value) }
}

/// The ink the platform theme publishes over the window face, as red, green and blue.
pub fn window_text() -> (u8, u8, u8) {
    on_app_thread();
    // SAFETY: the application exists on this thread.
    let [_, red, green, blue] = unsafe { tessera_qt_window_text() }.to_be_bytes();
    (red, green, blue)
}

/// Publishes `(red, green, blue)` as the ink over the window face of the application palette,
/// as the platform theme does when it switches schemes.
pub fn set_window_text((red, green, blue): (u8, u8, u8)) {
    on_app_thread();
    let value = c_int::from(red) << 16 | c_int::from(green) << 8 | c_int::from(blue);
    // SAFETY: as `set_highlight`.
    unsafe { tessera_qt_set_window_text(value) }
}

/// Publishes `(red, green, blue)` as the accent of the application palette, as the platform
/// theme does when the user picks another.
pub fn set_highlight((red, green, blue): (u8, u8, u8)) {
    on_app_thread();
    let value = c_int::from(red) << 16 | c_int::from(green) << 8 | c_int::from(blue);
    // SAFETY: the application exists on this thread; the call reads one integer.
    unsafe { tessera_qt_set_highlight(value) }
}

/// Paints `highlight` and the ink over it, `text`, as the accent of the application palette, over
/// the platform's: the platform accent ([`native_highlight`]) stays the one it published, and
/// [`watch_palette`] does not hear this change.
pub fn paint_accent((red, green, blue): (u8, u8, u8), text: (u8, u8, u8)) {
    on_app_thread();
    let rgb = |(red, green, blue): (u8, u8, u8)| {
        c_int::from(red) << 16 | c_int::from(green) << 8 | c_int::from(blue)
    };
    // SAFETY: as `set_highlight`.
    unsafe { tessera_qt_paint_accent(rgb((red, green, blue)), rgb(text)) }
}

/// Puts the accent of the platform theme (and the ink over it) back in the application palette.
pub fn restore_native_accent() {
    on_app_thread();
    // SAFETY: the application exists on this thread; the call takes no arguments.
    unsafe { tessera_qt_restore_native_accent() }
}

/// The accent the platform publishes now, as red, green and blue, whatever the application paints
/// over it ([`paint_accent`]).
pub fn native_highlight() -> (u8, u8, u8) {
    on_app_thread();
    // SAFETY: the application exists on this thread.
    let [_, red, green, blue] = unsafe { tessera_qt_native_highlight() }.to_be_bytes();
    (red, green, blue)
}

/// Calls `changed`, once the loop turns, each time the platform publishes another accent: the
/// application palette changing under the application, or a theme change. Replaces the watch
/// installed before; whether Qt watches.
pub fn watch_palette(mut changed: Box<dyn FnMut()>) -> bool {
    on_app_thread();
    let callback: Boxed = Box::new(move || {
        changed();
        true
    });
    // SAFETY: the context is freed by `release` when the watch is replaced, or at once when the
    // call refuses.
    unsafe { tessera_qt_watch_palette(tick, release, install(callback)) != 0 }
}
