// SPDX-License-Identifier: GPL-3.0-or-later
//! The accent in force: what a thread was told, what the platform reports, and what the threads
//! that nobody tells it read.

thread_local! {
    /// The user accent this thread was told to paint with: `Some(None)` is the system accent and
    /// `None` a thread that was told nothing. The application sets it
    /// ([`notify_accent`](crate::plugin::notify_accent)); a provider reads it where it paints.
    static USER_ACCENT: std::cell::Cell<Option<Option<[u8; 3]>>> =
        const { std::cell::Cell::new(None) };
}

/// An accent in force, for the threads that nobody tells it.
#[derive(Clone, Copy)]
struct Published {
    user: Option<[u8; 3]>,
    /// The raw accent in force, light then dark.
    raw: [[u8; 3]; 2],
}

static PUBLISHED: std::sync::Mutex<Option<Published>> = std::sync::Mutex::new(None);

/// Publishes the accent in force on this thread to the threads that paint without being told one.
/// While no accent is known there is none to read.
pub fn publish_accent_in_force() {
    let raw = raw_accent_in_force(false).zip(raw_accent_in_force(true));
    let accent = raw.map(|(light, dark)| Published {
        user: user_accent(),
        raw: [light, dark],
    });
    *PUBLISHED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = accent;
}

/// The published accent, on a thread that was told nothing.
fn published() -> Option<Published> {
    if USER_ACCENT.with(std::cell::Cell::get).is_some() {
        return None;
    }
    *PUBLISHED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The user accent in force on this thread, or the published one ([`publish_accent_in_force`]) on a
/// thread that was told nothing: `None` means the system accent.
#[must_use]
pub fn user_accent() -> Option<[u8; 3]> {
    USER_ACCENT
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| published().and_then(|accent| accent.user))
}

pub(crate) fn set_user_accent(accent: Option<[u8; 3]>) {
    USER_ACCENT.with(|cell| cell.set(Some(accent)));
}

thread_local! {
    /// The platform accent the provider reports on this thread; `None` until it does.
    pub(super) static SYSTEM_ACCENT: std::cell::Cell<Option<[u8; 3]>> = const { std::cell::Cell::new(None) };
    /// The shades of the platform accent the platform fills a control with, light then dark;
    /// `None` where it fills with the accent itself.
    static SYSTEM_SHADES: std::cell::Cell<Option<[[u8; 3]; 2]>> =
        const { std::cell::Cell::new(None) };
}

/// A provider reports the platform accent it reads, as an input of the core: the page shows the
/// swatch of the accent in force from it ([`swatch_hex`](super::swatch_hex)).
pub fn report_system_accent(accent: [u8; 3]) {
    report_system_shades(accent, None);
}

/// [`report_system_accent`] with the shade the platform fills a control with in each scheme.
pub(crate) fn report_system_shades(accent: [u8; 3], shades: Option<[[u8; 3]; 2]>) {
    SYSTEM_ACCENT.with(|cell| cell.set(Some(accent)));
    SYSTEM_SHADES.with(|cell| cell.set(shades));
}

/// Forgets the platform accent: no provider on this thread reports one any more.
pub(crate) fn forget_system_accent() {
    SYSTEM_ACCENT.with(|cell| cell.set(None));
    SYSTEM_SHADES.with(|cell| cell.set(None));
}

/// The chosen colour before Tessera adjusts it for marks and outlines.
#[must_use]
pub fn raw_accent_in_force(dark: bool) -> Option<[u8; 3]> {
    user_accent().or_else(|| {
        SYSTEM_SHADES
            .with(std::cell::Cell::get)
            .map(|shades| shades[usize::from(dark)])
            .or_else(|| SYSTEM_ACCENT.with(std::cell::Cell::get))
            .or_else(|| published().map(|accent| accent.raw[usize::from(dark)]))
    })
}
