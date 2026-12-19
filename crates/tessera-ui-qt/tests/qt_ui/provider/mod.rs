// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt provider itself: the plugin header, the peer factory, the toast the bridge hands to
//! the QML, translators, wake trigger and chords.

mod dark_fill;
mod drawn_probe;
mod peer_factory;
mod qt_translators;
mod selection;
mod shortcut_chord;
mod toast;
mod wake_trigger;

/// The tests of this group.
pub fn tests() -> Vec<(&'static str, fn())> {
    [
        dark_fill::TESTS,
        drawn_probe::TESTS,
        peer_factory::TESTS,
        selection::TESTS,
        qt_translators::TESTS,
        shortcut_chord::TESTS,
        toast::TESTS,
        wake_trigger::TESTS,
    ]
    .concat()
}
