// SPDX-License-Identifier: GPL-3.0-or-later
//! The appearance a person chose, put in force.

use std::ffi::{c_char, c_int};

use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::toolkit::appearance::{keeps_native_palette, palette_dark, preferred_kde_schemes};
use tessera_ui::toolkit::names::Color;

use super::on_app_thread;

thread_local! {
    static SCHEME: std::cell::Cell<Option<SchemeChoice>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn refresh_scheme() {
    if let Some(choice) = SCHEME.get() {
        apply_scheme(choice);
    }
}

unsafe extern "C" {
    fn tessera_qt_apply_scheme(code: c_int, fallback: Appearance);
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tessera_qt_prefers_high_contrast() -> bool {
    tessera_ui_platform_freedesktop::prefers_high_contrast()
}

// The C++ shim reads the result of the shared scheme decision; no Qt object crosses this ABI.
#[unsafe(no_mangle)]
extern "C" fn tessera_qt_preferred_scheme(code: c_int, index: usize) -> *const c_char {
    preferred_kde_schemes(code == c_int::from(SchemeChoice::Dark.code()))
        .get(index)
        .map_or(std::ptr::null(), |name| name.as_ptr())
}

#[unsafe(no_mangle)]
extern "C" fn tessera_qt_palette_dark(red: f64, green: f64, blue: f64) -> bool {
    palette_dark([red, green, blue])
}

#[unsafe(no_mangle)]
extern "C" fn tessera_qt_keep_palette(code: c_int, dark: bool, high_contrast: bool) -> bool {
    let choice = match u8::try_from(code).ok().and_then(SchemeChoice::from_code) {
        Some(choice) => choice,
        // The shim historically classified unknown nonzero codes as Light.
        None => SchemeChoice::Light,
    };
    keeps_native_palette(choice, dark, high_contrast)
}

/// `tessera_qt_appearance`: the colours of one appearance as `0xRRGGBB` values.
#[repr(C)]
pub(super) struct Appearance {
    window: c_int,
    ink: c_int,
    field: c_int,
    control: c_int,
    weak_ink: c_int,
    link: c_int,
}

impl Appearance {
    /// The colours of the core's table.
    pub(super) fn of_the_core(dark: bool) -> Self {
        let value = |role: Color| {
            let [red, green, blue] = role.srgb(dark).map(c_int::from);
            red << 16 | green << 8 | blue
        };
        Self {
            window: value(Color::WindowBackground),
            ink: value(Color::Text),
            field: value(Color::Field),
            control: value(Color::Surface),
            weak_ink: value(Color::DisabledText),
            link: value(Color::Accent),
        }
    }
}

/// Puts the appearance `choice` names in force: the platform theme is asked for its palette in
/// that appearance, a desktop that has none gets the colours of the core, and Kirigami is told
/// the window roles.
pub fn apply_scheme(choice: SchemeChoice) {
    on_app_thread();
    SCHEME.set(Some(choice));
    let fallback = Appearance::of_the_core(choice == SchemeChoice::Dark);
    // SAFETY: the application exists on this thread; the call reads plain integers.
    unsafe { tessera_qt_apply_scheme(c_int::from(choice.code()), fallback) }
}
