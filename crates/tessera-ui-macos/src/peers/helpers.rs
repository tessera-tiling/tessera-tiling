// SPDX-License-Identifier: GPL-3.0-or-later
//! Small shared reads of the table and of a node.

use std::cell::RefCell;
use std::ptr::NonNull;

use block2::{RcBlock, StackBlock};
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSColor, NSLayoutConstraintOrientation, NSLayoutPriority,
    NSLayoutPriorityDefaultHigh, NSLayoutPriorityRequired, NSView,
};
use tessera_ui::toolkit::component::NodeState;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::{
    ChildHint, ContainerHint, GiveWay, TranslationTable, child_form, container_form,
};
use tessera_ui::toolkit::names::{Color, ColorSpec, Measure, Tint};

use tessera_ui_tables::macos::AppKitTable;

/// How the core places `node` among its siblings in the form it is in.
pub(crate) const fn child(node: &ResolvedNode) -> ChildHint {
    child_form(&node.layout, node.compact)
}

/// How the core arranges the children of `node` in the form it is in.
pub(crate) fn container(node: &ResolvedNode) -> ContainerHint {
    container_form(&node.layout, node.look, node.compact, &node.drawn)
}

/// How firmly a part holds its width against a row too narrow for it: the compression
/// resistance AppKit compares. A part that gives way late holds one step above the priority
/// AppKit gives a label, so the one that gives way early yields first.
pub(crate) fn give_way(rule: GiveWay) -> NSLayoutPriority {
    match rule {
        GiveWay::Never => NSLayoutPriorityRequired - 1.0,
        GiveWay::Late => NSLayoutPriorityDefaultHigh + 1.0,
        GiveWay::Early => NSLayoutPriorityDefaultHigh,
    }
}

/// Lets a whole container that gives way early yield its width as soon as the text of a row does.
pub(super) fn yield_width(view: &NSView, rule: GiveWay) {
    if rule != GiveWay::Early {
        return;
    }
    view.setContentCompressionResistancePriority_forOrientation(
        priority(&AppKitTable, Measure::RowTextCompressionResistance),
        NSLayoutConstraintOrientation::Horizontal,
    );
}

/// A layout priority the table names, in the unit AppKit takes.
pub(super) fn priority(table: &AppKitTable, name: Measure) -> f32 {
    table.metric(name) as f32
}

/// The colour of a text whose ink is `color`: the core shades the accent until small text reads.
pub(crate) fn text_color(color: Color) -> Retained<NSColor> {
    match color {
        Color::Accent => declared_color(|dark| {
            let ground = |role: Color| {
                super::controls::hex_of_color(&system_color(role))
                    .and_then(|hex| tessera_ui::accent::parse_hex_rgb(&hex))
                    .unwrap_or_else(|| role.srgb(dark))
            };
            tessera_ui::accent::AccentPaint::in_preferences(
                super::controls::raw_accent_rgb(dark),
                dark,
                ground(Color::WindowBackground),
                ground(Color::Card),
                ground(Color::Sidebar),
            )
            .text()
        }),
        other => system_color(other),
    }
}

fn native_ink(
    role: Color,
    native: fn() -> Retained<NSColor>,
    drawn: Option<tessera_ui::toolkit::drawn::DrawnValues>,
) -> Retained<NSColor> {
    use objc2_app_kit::{NSColorSpace, NSWorkspace};
    use tessera_ui::wcag::{composite, minimum_contrast, readable};

    let high = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
    if minimum_contrast(role, high).is_none() {
        return native();
    }
    appearance_color(move |dark| {
        let ground = drawn
            .and_then(|drawn| {
                super::controls::hex_of_color(&crate::preferences::widgets::card_color(&drawn))
            })
            .and_then(|hex| tessera_ui::accent::parse_hex_rgb(&hex))
            .unwrap_or_else(|| super::controls::card_rgb(dark));
        if let Some(srgb) = native().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()) {
            let ink = [
                srgb.redComponent(),
                srgb.greenComponent(),
                srgb.blueComponent(),
            ]
            .map(|channel| (channel * 255.0).round() as u8);
            let original = composite(ink, ground, srgb.alphaComponent());
            let adjusted = readable(role, original, &[ground], high);
            if adjusted == original {
                srgb
            } else {
                crate::thumbnail::srgb(adjusted, 1.0)
            }
        } else {
            let adjusted = readable(role, role.srgb(dark), &[ground], high);
            crate::thumbnail::srgb(adjusted, 1.0)
        }
    })
}

pub(crate) fn search_section_color(
    drawn: tessera_ui::toolkit::drawn::DrawnValues,
) -> Retained<NSColor> {
    native_ink(
        tessera_ui::preferences::navigation::SearchHitRow::SECTION_INK,
        NSColor::secondaryLabelColor,
        Some(drawn),
    )
}

/// The system colour a name stands for: the one table from the core's names to AppKit's.
pub(crate) fn system_color(color: Color) -> Retained<NSColor> {
    match color {
        Color::WindowBackground => NSColor::windowBackgroundColor(),
        Color::Text => NSColor::labelColor(),
        Color::SecondaryText => native_ink(color, NSColor::secondaryLabelColor, None),
        Color::Outline => native_ink(color, NSColor::quaternaryLabelColor, None),
        Color::Separator => native_ink(color, NSColor::separatorColor, None),
        Color::DisabledText => native_ink(color, NSColor::disabledControlTextColor, None),
        Color::Accent => declared_color(super::accent_rgb),
        Color::Danger => declared_color(|dark| Color::Danger.srgb(dark)),
        Color::OnAccent => NSColor::alternateSelectedControlTextColor(),
        Color::Field => NSColor::textBackgroundColor(),
        Color::Card => NSColor::controlBackgroundColor(),
        Color::Sidebar => NSColor::underPageBackgroundColor(),
        Color::Inset => declared_color(|dark| Color::Inset.srgb(dark)),
        Color::Selection => declared_color(|dark| {
            tessera_ui::accent::accent_fill(super::controls::raw_accent_rgb(dark)).0
        }),
        Color::OverlayAccent => declared_color(|dark| {
            tessera_ui::accent::layout_card_fill(super::controls::raw_accent_rgb(dark))
        }),
        Color::OnSelection => NSColor::alternateSelectedControlTextColor(),
        Color::Surface => NSColor::controlBackgroundColor(),
        Color::Hover => NSColor::tertiarySystemFillColor(),
        Color::Focus => NSColor::keyboardFocusIndicatorColor(),
        Color::Success => NSColor::systemGreenColor(),
        Color::Warning => declared_color(|dark| Color::Warning.srgb(dark)),
        Color::OnDanger => NSColor::alternateSelectedControlTextColor(),
        Color::Overlay => declared_color(|dark| Color::Overlay.srgb(dark)),
        Color::OnOverlay => declared_color(|dark| Color::OnOverlay.srgb(dark)),
        Color::ToastFill => declared_color(|dark| Color::ToastFill.srgb(dark)),
        Color::ToastErrorFill => declared_color(|dark| Color::ToastErrorFill.srgb(dark)),
        Color::ToastOsdFill => declared_color(|dark| Color::ToastOsdFill.srgb(dark)),
    }
}

/// A colour the core declares as sRGB bytes per scheme (`pick(dark)`), resolved in the appearance
/// it is drawn in, so a theme switch needs no rebuild.
pub(crate) fn declared_color(pick: impl Fn(bool) -> [u8; 3] + 'static) -> Retained<NSColor> {
    let provider = RcBlock::new(move |appearance: NonNull<NSAppearance>| {
        // SAFETY: AppKit passes a live appearance for the duration of the call.
        let dark = crate::thumbnail::is_dark(unsafe { appearance.as_ref() });
        let made = crate::thumbnail::srgb(pick(dark), 1.0);
        // SAFETY: the provider returns an autoreleased color, which the caller retains.
        unsafe { NonNull::new_unchecked(Retained::autorelease_ptr(made)) }
    });
    // SAFETY: the block returns a valid color pointer, as the method requires.
    unsafe { NSColor::colorWithName_dynamicProvider(None, &provider) }
}

fn appearance_color(pick: impl Fn(bool) -> Retained<NSColor> + 'static) -> Retained<NSColor> {
    let provider = RcBlock::new(move |appearance: NonNull<NSAppearance>| {
        // SAFETY: AppKit passes a live appearance for the duration of the call.
        let appearance = unsafe { appearance.as_ref() };
        let dark = crate::thumbnail::is_dark(appearance);
        let made = RefCell::new(None);
        appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
            *made.borrow_mut() = Some(pick(dark));
        }));
        let made = made.into_inner().expect("the colour was resolved");
        // SAFETY: the provider returns an autoreleased color, which the caller retains.
        unsafe { NonNull::new_unchecked(Retained::autorelease_ptr(made)) }
    });
    // SAFETY: the block returns a valid color pointer, as the method requires.
    unsafe { NSColor::colorWithName_dynamicProvider(None, &provider) }
}

/// A [`ColorSpec`] as AppKit's colour, resolved in the appearance current when it is called:
/// the role's system colour, moved toward the mixed role, at the spec's opacity. A plain role
/// stays the dynamic system colour itself.
pub fn spec_color(spec: ColorSpec) -> Retained<NSColor> {
    let mut color = system_color(spec.role);
    if spec.alpha >= 100 && spec.mix.is_none() {
        return color;
    }
    if let Some(mix) = spec.mix
        && let Some(blended) = color.blendedColorWithFraction_ofColor(
            f64::from(mix.percent) / 100.0,
            &system_color(mix.with),
        )
    {
        color = blended;
    }
    color.colorWithAlphaComponent(f64::from(spec.alpha) / 100.0)
}

/// [`spec_color`] that follows the appearance it is drawn in, so a theme switch needs no rebuild.
pub(crate) fn dynamic_spec_color(pick: impl Fn(bool) -> ColorSpec + 'static) -> Retained<NSColor> {
    appearance_color(move |dark| spec_color(pick(dark)))
}

/// The system colour a name stands for, at `percent` of its strength. Whole, it is the system
/// colour itself, which follows the appearance and keeps its own opacity. In part, it is a
/// dynamic colour: `colorWithAlphaComponent` alone would fix it in the appearance current when
/// it is called, so the part tint resolves the system colour in the appearance it is drawn in.
pub(super) fn tinted(tint: Tint) -> Retained<NSColor> {
    let color = tint.color;
    if tint.percent >= 100 {
        return system_color(color);
    }
    let alpha = f64::from(tint.percent) / 100.0;
    let provider = RcBlock::new(move |appearance: NonNull<NSAppearance>| {
        let made = RefCell::new(None);
        // SAFETY: AppKit passes a live appearance for the duration of the call.
        unsafe { appearance.as_ref() }.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
            *made.borrow_mut() = Some(system_color(color).colorWithAlphaComponent(alpha));
        }));
        let made = made.into_inner().expect("the tint was made");
        // SAFETY: the provider returns an autoreleased color, which the caller retains.
        unsafe { NonNull::new_unchecked(Retained::autorelease_ptr(made)) }
    });
    // SAFETY: the block returns a valid color pointer, as the method requires.
    unsafe { NSColor::colorWithName_dynamicProvider(None, &provider) }
}

/// The state of a number node; a node that carries none asks for the knob and box of an empty
/// range.
pub(super) fn number_of(node: &ResolvedNode) -> tessera_ui::toolkit::component::NumberState {
    match &node.state {
        NodeState::Number(number) => number.clone(),
        _ => tessera_ui::toolkit::component::NumberState {
            value: 0,
            low: 0,
            high: 0,
            step: 1,
            draft: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use block2::StackBlock;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColorSpace,
    };
    use std::cell::{Cell, RefCell};

    /// The sRGB components and opacity of `color` as `name` draws it.
    fn drawn_in(name: &objc2_app_kit::NSAppearanceName, color: &NSColor) -> [f64; 4] {
        let appearance = NSAppearance::appearanceNamed(name).expect("a system appearance");
        let parts = Cell::new([0.0; 4]);
        appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
            let srgb = color
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("an sRGB color");
            parts.set([
                srgb.redComponent(),
                srgb.greenComponent(),
                srgb.blueComponent(),
                srgb.alphaComponent(),
            ]);
        }));
        parts.get()
    }

    #[test]
    fn a_whole_tint_made_in_the_dark_is_drawn_in_the_light_as_the_system_colour() {
        // SAFETY: system appearance names.
        let (dark, light) = unsafe { (NSAppearanceNameDarkAqua, NSAppearanceNameAqua) };
        for color in [Color::Field, Color::SecondaryText] {
            let made = RefCell::new(None);
            NSAppearance::appearanceNamed(dark)
                .expect("the dark appearance")
                .performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                    *made.borrow_mut() = Some(tinted(Tint {
                        color,
                        percent: 100,
                    }));
                }));
            let made = made.into_inner().expect("the tint was made");
            assert_eq!(
                drawn_in(light, &made),
                drawn_in(light, &system_color(color)),
                "{color:?}"
            );
        }
    }

    #[test]
    fn a_part_tint_made_in_the_dark_is_drawn_in_each_appearance_by_its_own_system_colour() {
        // SAFETY: system appearance names.
        let (dark, light) = unsafe { (NSAppearanceNameDarkAqua, NSAppearanceNameAqua) };
        let made = RefCell::new(None);
        NSAppearance::appearanceNamed(dark)
            .expect("the dark appearance")
            .performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                *made.borrow_mut() = Some(tinted(Tint {
                    color: Color::SecondaryText,
                    percent: 8,
                }));
            }));
        let made = made.into_inner().expect("the tint was made");
        for name in [light, dark] {
            let system = drawn_in(name, &system_color(Color::SecondaryText));
            let part = drawn_in(name, &made);
            assert_eq!(part[..3], system[..3]);
            assert!((part[3] - 0.08).abs() < 1e-6);
        }
    }
    /// The warning color is the amber the core declares in each scheme, not `systemOrange`.
    #[test]
    fn the_warning_color_is_the_core_amber_in_both_schemes() {
        let color = system_color(Color::Warning);
        for (name, dark) in [
            // SAFETY: the AppKit appearance-name constants are immutable statics, valid for the process lifetime.
            (unsafe { NSAppearanceNameAqua }, false),
            // SAFETY: as above.
            (unsafe { NSAppearanceNameDarkAqua }, true),
        ] {
            let got = drawn_in(name, &color);
            let want = Color::Warning.srgb(dark);
            for k in 0..3 {
                assert!(
                    (got[k] * 255.0 - f64::from(want[k])).abs() < 1.5,
                    "{dark} {got:?} {want:?}"
                );
            }
        }
    }

    /// An on chip wears the live system accent at the core's share, never a fixed colour.
    /// The accent in force in the shade of one scheme.
    fn accent_of(dark: bool) -> Retained<NSColor> {
        crate::thumbnail::srgb(crate::peers::accent_rgb(dark), 1.0)
    }

    #[test]
    fn chip_follows_control_accent() {
        // SAFETY: system appearance names.
        let (dark, light) = unsafe { (NSAppearanceNameDarkAqua, NSAppearanceNameAqua) };
        let tint = Tint::CHIP_ON_FILL;
        for name in [light, dark] {
            let chip = drawn_in(name, &tinted(tint));
            let accent = drawn_in(name, &accent_of(name == dark));
            assert_eq!(chip[..3], accent[..3], "{name:?}");
            assert!(
                (chip[3] - f64::from(tint.percent) / 100.0).abs() < 1e-6,
                "{name:?}"
            );
        }
    }

    /// The chip re-resolves when the accent's appearance changes: a tint made once in the
    /// dark draws in each appearance by that appearance's accent, with no rebuild.
    #[test]
    fn chip_fill_tracks_the_accent_across_appearances_without_rebuild() {
        // SAFETY: system appearance names.
        let (dark, light) = unsafe { (NSAppearanceNameDarkAqua, NSAppearanceNameAqua) };
        let made = RefCell::new(None);
        NSAppearance::appearanceNamed(dark)
            .expect("the dark appearance")
            .performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                *made.borrow_mut() = Some(tinted(Tint::CHIP_ON_FILL));
            }));
        let made = made.into_inner().expect("the tint was made");
        for name in [light, dark] {
            assert_eq!(
                drawn_in(name, &made)[..3],
                drawn_in(name, &accent_of(name == dark))[..3],
                "{name:?}"
            );
        }
    }
}
