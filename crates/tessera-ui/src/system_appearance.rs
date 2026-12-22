// SPDX-License-Identifier: GPL-3.0-or-later
//! The system appearance port: what the platform paints with (its accent) and when that changes.
//!
//! A provider supplies only the mechanism ([`SystemAppearanceSource`]): the accent the platform
//! names now and a notification when it changes. The core owns the response: on every change it
//! reports the new platform accent and its shades ([`crate::accent::report_system_accent`]), so the accent in
//! force is resolved again ([`crate::accent::accent_in_force`]), and asks every open surface to
//! realize again through the same accent listeners a saved user accent runs
//! ([`crate::plugin::connect_accent_changed`]). No provider decides when or what to repaint.

use std::cell::RefCell;
use std::rc::Rc;

/// Whether a source announces platform changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppearanceWatch {
    /// Every change of the platform appearance is announced.
    Watching,
    /// The platform offers no change notification here: the accent read when following stays
    /// until the source is followed again.
    Unsupported,
}

/// The platform appearance as a provider reads it: the mechanism behind the port.
pub trait SystemAppearanceSource {
    /// The accent the platform names now, as sRGB bytes; `None` when it names none.
    fn accent(&self) -> Option<[u8; 3]>;
    /// The shades of [`Self::accent`] the platform fills a control with, light then dark; `None`
    /// where it fills with the accent itself.
    fn accent_shades(&self) -> Option<[[u8; 3]; 2]> {
        None
    }
    /// Starts calling `changed` on the UI thread each time the platform appearance changes,
    /// or answers [`AppearanceWatch::Unsupported`] and calls nothing.
    fn watch(&self, changed: Rc<dyn Fn()>) -> AppearanceWatch;
}

thread_local! {
    /// The source this thread follows, and the generation that tells its announcements from
    /// those of a source it followed before.
    static FOLLOWED: RefCell<(u64, Option<Rc<dyn SystemAppearanceSource>>)> =
        const { RefCell::new((0, None)) };
}

/// Follows `source` on this thread: its accent is the platform accent from now on, and each
/// change it announces re-resolves the accent in force and realizes every open surface again.
/// A source followed before is no longer heard.
pub fn follow_system_appearance(source: Rc<dyn SystemAppearanceSource>) -> AppearanceWatch {
    let generation = FOLLOWED.with_borrow_mut(|(generation, followed)| {
        *generation += 1;
        *followed = Some(Rc::clone(&source));
        *generation
    });
    report(source.as_ref());
    source.watch(Rc::new(move || system_appearance_changed(generation)))
}

/// Stops following the source this thread follows: its changes are no longer heard and the
/// platform accent it reported is no longer in force. A provider calls it when it ends.
pub fn stop_following_system_appearance() {
    FOLLOWED.with_borrow_mut(|(generation, followed)| {
        *generation += 1;
        *followed = None;
    });
    crate::accent::forget_system_accent();
}

/// Reports the platform accent `source` names; one it does not name keeps the last.
fn report(source: &dyn SystemAppearanceSource) {
    if let Some(accent) = source.accent() {
        crate::accent::report_system_shades(accent, source.accent_shades());
    }
}

/// The followed source of `generation` announced a change.
fn system_appearance_changed(generation: u64) {
    let source = FOLLOWED.with_borrow(|(current, followed)| {
        (*current == generation).then(|| followed.clone()).flatten()
    });
    if let Some(source) = source {
        report(source.as_ref());
        crate::plugin::refresh_accent();
    }
}
