// SPDX-License-Identifier: GPL-3.0-or-later
//! The appearance a person chose, put in force.

use std::ffi::c_int;

use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::toolkit::names::Color;

use super::on_app_thread;

unsafe extern "C" {
    fn tessera_qt_apply_scheme(code: c_int, fallback: Appearance);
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
    let fallback = Appearance::of_the_core(choice == SchemeChoice::Dark);
    // SAFETY: the application exists on this thread; the call reads plain integers.
    unsafe { tessera_qt_apply_scheme(c_int::from(choice.code()), fallback) }
}
