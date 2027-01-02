// SPDX-License-Identifier: GPL-3.0-or-later
//! A change of the system accent repaints what is open: the provider binds the platform
//! notification behind the core port ([`crate::system_appearance`]), the core re-resolves the
//! accent in force, and the colour read back from the realized previews must be that accent.
//! A model holding the new colour while a widget still paints the old one fails here.

use crate::adapters::FakeSystemAppearance;
use std::rc::Rc;

use tessera_ui::toolkit::names::Color;

use crate::accent::{AccentPart, AccentUptake, accent_in_force, system_accent_answers};
use crate::system_appearance::{follow_system_appearance, stop_following_system_appearance};
use crate::toolkit::native_exceptions::ACCENT_SYSTEM_CEILING;
use crate::toolkit::profile::Profile;

/// The open Preferences window of a provider, with its layout previews.
pub trait RealizedAccent {
    /// Opens the window on the page that shows the layout previews. The core already follows the
    /// platform appearance the test stands in for.
    fn open(&mut self);
    /// Runs the native work queued after a change, so a repaint lands.
    fn settle(&mut self);
    /// Whether the window shows the dark scheme.
    fn dark(&self) -> bool;
    /// Whether a realized preview paints `rgb`, read back from the native widget (its pixels or
    /// the native colour it was handed), never from the model.
    fn preview_paints(&self, rgb: [u8; 3]) -> bool;
    /// The accent colour one open node showing `part` paints, read back from the native control
    /// (the tint, CSS colour or palette role it was handed), never from the model; `None` when
    /// the provider leaves `part` to the system accent or shows no such node.
    fn part_accent(&self, part: AccentPart) -> Option<[u8; 3]>;
    /// Whether system-following leaves this part to the native toolkit.
    fn system_part_is_native(&self, _part: AccentPart) -> bool {
        false
    }
    /// Expected paint for a tintable part, using the native ground when necessary.
    fn expected_part_accent(&self, part: AccentPart, mark: [u8; 3]) -> [u8; 3] {
        if part == AccentPart::PrimaryButton {
            let raw =
                crate::accent::raw_accent_in_force(self.dark()).expect("the accent is in force");
            crate::accent::accent_fill(raw).0
        } else {
            mark
        }
    }
    /// Closes the window.
    fn close(&mut self);
}

/// A custom accent no platform ships, so a part that keeps the system accent cannot match it.
const SYNTHETIC_ACCENT: [u8; 3] = [0xb0, 0x3a, 0x8c];

struct RestoreAccent(Option<[u8; 3]>);

impl Drop for RestoreAccent {
    fn drop(&mut self) {
        stop_following_system_appearance();
        crate::plugin::notify_accent(self.0);
    }
}

/// Checks two system reports, a free colour, a report during the override, and restoration.
pub fn assert_accent_refresh_conforms<P: Profile>(
    surface: &mut impl RealizedAccent,
    source: Rc<FakeSystemAppearance>,
) {
    let _restore = RestoreAccent(crate::accent::user_accent());
    crate::plugin::notify_accent(None);
    follow_system_appearance(source.clone());
    surface.open();
    surface.settle();
    let tile = |dark| {
        let accent =
            crate::accent::raw_accent_in_force(dark).expect("the platform names an accent");
        crate::accent::accent_fill(accent).0
    };
    let mut after = tile(surface.dark());
    assert!(
        surface.preview_paints(after),
        "missing initial tile {after:?}"
    );
    for system in [[0xc6, 0x46, 0x00], [0x10, 0x7c, 0x10]] {
        source.change(Some(system));
        surface.settle();
        let before = after;
        after = tile(surface.dark());
        assert_ne!(after, before, "each system report must move the accent");
        assert!(
            surface.preview_paints(after),
            "missing system tile {after:?}"
        );
        assert!(
            !surface.preview_paints(before),
            "stale system tile {before:?}"
        );
    }
    crate::plugin::notify_accent(Some(SYNTHETIC_ACCENT));
    surface.settle();
    let custom = accent_in_force(surface.dark()).expect("the user accent is in force");
    let chosen = tile(surface.dark());
    assert!(
        surface.preview_paints(chosen),
        "missing custom tile {chosen:?}"
    );
    assert!(
        !surface.preview_paints(after),
        "stale system tile {after:?}"
    );
    assert_tinted_parts_paint::<P>(surface, custom);
    source.change(Some([0x65, 0x42, 0xb5]));
    surface.settle();
    assert_eq!(
        tile(surface.dark()),
        chosen,
        "a system report displaced the override"
    );
    assert!(
        surface.preview_paints(chosen),
        "the override disappeared from the open preview"
    );
    assert_tinted_parts_paint::<P>(surface, custom);
    crate::plugin::notify_accent(None);
    surface.settle();
    let restored = tile(surface.dark());
    assert_ne!(
        restored, after,
        "resuming must pick up the system report made during override"
    );
    assert!(
        surface.preview_paints(restored),
        "missing restored tile {restored:?}"
    );
    assert!(
        !surface.preview_paints(chosen),
        "stale custom tile {chosen:?}"
    );
    let resumed = accent_in_force(surface.dark()).expect("the system accent is in force");
    use strum::IntoEnumIterator;
    for part in AccentPart::iter().filter(|part| P::accent_uptake(*part) == AccentUptake::Tinted) {
        let expected = (!surface.system_part_is_native(part))
            .then(|| surface.expected_part_accent(part, resumed));
        assert_eq!(
            surface.part_accent(part),
            expected,
            "{part:?} after system follow resumes"
        );
    }
    surface.close();
}

fn assert_tinted_parts_paint<P: Profile>(surface: &impl RealizedAccent, accent: [u8; 3]) {
    use strum::IntoEnumIterator;
    for part in AccentPart::iter().filter(|part| P::accent_uptake(*part) == AccentUptake::Tinted) {
        let expected = surface.expected_part_accent(part, accent);
        assert_eq!(
            surface.part_accent(part),
            Some(expected),
            "accent conformance: {part:?} is answered tinted but does not paint the accent in force"
        );
    }
}

/// Panics when `P` leaves more accent-bearing parts to the system accent than the ceiling of
/// `provider` allows.
pub fn assert_accent_ceiling<P: Profile>(provider: &str) {
    let ceiling = ACCENT_SYSTEM_CEILING
        .iter()
        .find(|(name, _)| *name == provider)
        .map(|(_, ceiling)| *ceiling)
        .unwrap_or_else(|| panic!("{provider} has no accent ceiling"));
    let answers = system_accent_answers::<P>();
    assert!(
        answers <= ceiling,
        "{provider}: {answers} parts keep the system accent, past its ceiling {ceiling}"
    );
}

/// Exercise the provider's paint output after each live change on its reported ground.
pub fn assert_accent_paint(
    dark: bool,
    ground: [u8; 3],
    check: impl Fn(crate::accent::AccentPaint) -> [u8; 3],
) {
    let previous = crate::accent::user_accent();
    for pick in [[205, 77, 32], [53, 132, 228], [175, 255, 0], [30, 170, 70]] {
        crate::plugin::notify_accent(Some(pick));
        let paint = crate::accent::AccentPaint::new(pick, dark, ground);
        assert_eq!(
            check(paint),
            paint.action(true).0,
            "primary fill for {pick:?} on {ground:?}"
        );
    }
    crate::plugin::notify_accent(previous);
}

/// Compare the provider's exposed fill and label with the core output, and hold its secondary
/// ink to the contrast of its role on every ground it is painted on.
pub fn assert_permission_paint(
    paint: crate::accent::AccentPaint,
    text: [u8; 3],
    high: bool,
    secondary: [u8; 3],
    grounds: &[[u8; 3]],
    level: impl Fn(bool) -> ([u8; 3], [u8; 3]),
) {
    if let Some(ratio) = tessera_ui::wcag::minimum_contrast(Color::SecondaryText, high) {
        for &ground in grounds {
            let ink = secondary.map(f64::from);
            let ground = ground.map(f64::from);
            assert!(
                tessera_ui::wcag::contrast_ratio(ink, ground) >= ratio,
                "secondary text on {ground:?}"
            );
        }
    }
    for chosen in [false, true] {
        assert_eq!(
            level(chosen),
            paint.permission(chosen, text),
            "AI Agents chosen={chosen}"
        );
    }
}
