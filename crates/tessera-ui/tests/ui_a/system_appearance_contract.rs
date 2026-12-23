// SPDX-License-Identifier: GPL-3.0-or-later
//! The system appearance port: a provider supplies only the platform accent and the change
//! notification ([`SystemAppearanceSource`]); the core re-resolves the accent in force and asks
//! every open surface to realize again ([`connect_accent_changed`]). The fake source stands for
//! the platform: a change it announces must reach the surfaces with the new accent in force.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_ui::accent::{accent_in_force, painted_accent, swatch_hex, to_hex};
use tessera_ui::plugin::{connect_accent_changed, notify_accent};
use tessera_ui::system_appearance::{
    AppearanceWatch, SystemAppearanceSource, follow_system_appearance,
    stop_following_system_appearance,
};
use tessera_ui_test_support::adapters::FakeSystemAppearance;
use tessera_ui_test_support::assert_eq;

const BLUE: [u8; 3] = [0x35, 0x84, 0xe4];
const ORANGE: [u8; 3] = [0xff, 0x80, 0x00];
const TEAL: [u8; 3] = [0x00, 0x80, 0x80];

/// How many times the surfaces were asked to realize again, and the accent in force each time.
fn refreshes() -> Rc<RefCell<Vec<Option<[u8; 3]>>>> {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&heard);
    connect_accent_changed(move |_| sink.borrow_mut().push(accent_in_force(false)));
    heard
}

#[test]
fn following_a_source_puts_its_accent_in_force() {
    let source = FakeSystemAppearance::watching(Some(BLUE));
    assert_eq!(
        follow_system_appearance(source.clone()),
        AppearanceWatch::Watching
    );
    assert_eq!(accent_in_force(false), Some(painted_accent(BLUE, false)));
    assert_eq!(accent_in_force(true), Some(painted_accent(BLUE, true)));
    assert_eq!(swatch_hex(true, ""), to_hex(BLUE));
}

/// A platform that fills a control with a shade of its accent, as Fluent does.
struct Shaded;

impl SystemAppearanceSource for Shaded {
    fn accent(&self) -> Option<[u8; 3]> {
        Some(BLUE)
    }

    fn accent_shades(&self) -> Option<[[u8; 3]; 2]> {
        Some([TEAL, ORANGE])
    }

    fn watch(&self, _changed: Rc<dyn Fn()>) -> AppearanceWatch {
        AppearanceWatch::Unsupported
    }
}

#[test]
fn the_accent_in_force_is_the_shade_the_platform_reports_for_the_scheme() {
    follow_system_appearance(Rc::new(Shaded));
    assert_eq!(accent_in_force(false), Some(painted_accent(TEAL, false)));
    assert_eq!(accent_in_force(true), Some(painted_accent(ORANGE, true)));
    assert_eq!(
        swatch_hex(true, ""),
        to_hex(BLUE),
        "the swatch shows the accent itself"
    );
    notify_accent(Some(BLUE));
    assert_eq!(
        accent_in_force(false),
        Some(painted_accent(BLUE, false)),
        "a user accent has no platform shade"
    );
    notify_accent(None);
    follow_system_appearance(FakeSystemAppearance::watching(Some(BLUE)));
    assert_eq!(
        accent_in_force(false),
        Some(painted_accent(BLUE, false)),
        "the shades leave with the source that reported them"
    );
}

#[test]
fn a_platform_change_re_resolves_the_accent_and_refreshes_every_surface() {
    let source = FakeSystemAppearance::watching(Some(BLUE));
    follow_system_appearance(source.clone());
    let heard = refreshes();
    source.change(Some(ORANGE));
    assert_eq!(*heard.borrow(), [Some(painted_accent(ORANGE, false))]);
    assert_eq!(swatch_hex(true, ""), to_hex(ORANGE));
}

#[test]
fn a_user_accent_stays_in_force_across_a_platform_change() {
    let source = FakeSystemAppearance::watching(Some(BLUE));
    follow_system_appearance(source.clone());
    notify_accent(Some(TEAL));
    let heard = refreshes();
    source.change(Some(ORANGE));
    assert_eq!(*heard.borrow(), [Some(painted_accent(TEAL, false))]);
    assert_eq!(
        swatch_hex(true, ""),
        to_hex(ORANGE),
        "the swatch follows the platform"
    );
    notify_accent(None);
}

#[test]
fn a_source_no_longer_followed_leaves_no_accent_and_is_not_heard() {
    let source = FakeSystemAppearance::watching(Some(BLUE));
    follow_system_appearance(source.clone());
    stop_following_system_appearance();
    assert_eq!(accent_in_force(false), None);
    let heard = refreshes();
    source.change(Some(ORANGE));
    assert_eq!(*heard.borrow(), []);
    assert_eq!(accent_in_force(false), None);
}

#[test]
fn a_platform_that_names_no_accent_keeps_the_last_one_it_named() {
    let source = FakeSystemAppearance::watching(Some(BLUE));
    follow_system_appearance(source.clone());
    let heard = refreshes();
    source.change(None);
    assert_eq!(*heard.borrow(), [Some(painted_accent(BLUE, false))]);
}

#[test]
fn a_source_that_cannot_watch_says_so_and_still_reports_its_accent() {
    let source = FakeSystemAppearance::unsupported(Some(BLUE));
    let heard = refreshes();
    assert_eq!(
        follow_system_appearance(source.clone()),
        AppearanceWatch::Unsupported
    );
    assert_eq!(accent_in_force(false), Some(painted_accent(BLUE, false)));
    source.change(Some(ORANGE));
    assert!(
        heard.borrow().is_empty(),
        "nothing watches, so nothing refreshes"
    );
    assert_eq!(accent_in_force(false), Some(painted_accent(BLUE, false)));
}

#[test]
fn a_new_source_replaces_the_one_followed_before() {
    let old = FakeSystemAppearance::watching(Some(BLUE));
    follow_system_appearance(old.clone());
    let new = FakeSystemAppearance::watching(Some(TEAL));
    follow_system_appearance(new.clone());
    let heard = refreshes();
    old.change(Some(ORANGE));
    assert!(
        heard.borrow().is_empty(),
        "the replaced source is no longer heard"
    );
    assert_eq!(accent_in_force(false), Some(painted_accent(TEAL, false)));
    new.change(Some(ORANGE));
    assert_eq!(*heard.borrow(), [Some(painted_accent(ORANGE, false))]);
}
