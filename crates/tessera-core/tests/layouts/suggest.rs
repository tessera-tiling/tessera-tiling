// SPDX-License-Identifier: GPL-3.0-or-later
//! Output shape classification and the layout suggested for each class.

use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, OutputClass, classify_output, suggest_layout};
use tessera_core::{PhysicalSize, PhysicalUnknown};

const NOT_PROVIDED: PhysicalSize = PhysicalSize::Unknown(PhysicalUnknown::NotProvided);
const IMPLAUSIBLE: PhysicalSize = PhysicalSize::Unknown(PhysicalUnknown::Implausible);
const UNSUPPORTED: PhysicalSize = PhysicalSize::Unknown(PhysicalUnknown::Unsupported);

const fn reported(width_mm: u32, height_mm: u32) -> PhysicalSize {
    PhysicalSize::Reported {
        width_mm,
        height_mm,
    }
}

fn frame(width: u32, height: u32) -> Rect {
    Rect::new(-1920, 0, width, height).expect("non-empty frame")
}

#[test]
fn every_output_shape_maps_to_its_class() {
    let cases = [
        (
            "16:9 unknown",
            1920,
            1080,
            NOT_PROVIDED,
            OutputClass::Standard,
        ),
        (
            "16:9 small",
            1920,
            1080,
            reported(527, 296),
            OutputClass::Standard,
        ),
        (
            "16:9 large",
            3840,
            2160,
            reported(1210, 680),
            OutputClass::Large,
        ),
        (
            "16:9 just large",
            3840,
            2160,
            reported(650, 366),
            OutputClass::Large,
        ),
        (
            "16:9 just below large",
            3840,
            2160,
            reported(649, 365),
            OutputClass::Standard,
        ),
        (
            "16:10",
            2560,
            1600,
            reported(597, 373),
            OutputClass::Standard,
        ),
        (
            "16:10 large unsupported",
            2560,
            1600,
            UNSUPPORTED,
            OutputClass::Standard,
        ),
        (
            "16:10 implausible",
            2560,
            1600,
            IMPLAUSIBLE,
            OutputClass::Standard,
        ),
        ("21:9", 3440, 1440, NOT_PROVIDED, OutputClass::Ultrawide),
        (
            "21:9 large",
            3440,
            1440,
            reported(800, 335),
            OutputClass::Ultrawide,
        ),
        (
            "exactly 2:1",
            2000,
            1000,
            NOT_PROVIDED,
            OutputClass::Ultrawide,
        ),
        (
            "just below 2:1",
            1999,
            1000,
            reported(700, 350),
            OutputClass::Large,
        ),
        (
            "32:9",
            5120,
            1440,
            reported(1190, 335),
            OutputClass::SuperUltrawide,
        ),
        (
            "exactly 3:1",
            3000,
            1000,
            NOT_PROVIDED,
            OutputClass::SuperUltrawide,
        ),
        (
            "just below 3:1",
            2999,
            1000,
            NOT_PROVIDED,
            OutputClass::Ultrawide,
        ),
        (
            "portrait",
            1080,
            1920,
            reported(296, 527),
            OutputClass::Portrait,
        ),
        (
            "portrait unknown",
            1440,
            2560,
            NOT_PROVIDED,
            OutputClass::Portrait,
        ),
        ("square", 1920, 1920, NOT_PROVIDED, OutputClass::Standard),
        (
            "square large",
            2160,
            2160,
            reported(700, 700),
            OutputClass::Large,
        ),
    ];
    for (name, width, height, physical, expected) in cases {
        assert_eq!(
            classify_output(frame(width, height), physical),
            expected,
            "{name}"
        );
    }
}

#[test]
fn every_class_suggests_its_layout() {
    let cases = [
        (OutputClass::Portrait, Some(LayoutId::Row)),
        (OutputClass::Standard, None),
        (OutputClass::Ultrawide, Some(LayoutId::Centered)),
        (OutputClass::SuperUltrawide, Some(LayoutId::AdaptiveColumns)),
        (OutputClass::Large, Some(LayoutId::Centered)),
    ];
    for (class, expected) in cases {
        assert_eq!(class.suggested_layout(), expected, "{class:?}");
    }
}

#[test]
fn a_suggestion_is_made_only_when_it_differs_from_the_current_layout() {
    let ultrawide = frame(3440, 1440);
    assert_eq!(
        suggest_layout(ultrawide, NOT_PROVIDED, LayoutId::Tall),
        Some(LayoutId::Centered)
    );
    assert_eq!(
        suggest_layout(ultrawide, NOT_PROVIDED, LayoutId::Centered),
        None
    );
    assert_eq!(
        suggest_layout(frame(1080, 1920), NOT_PROVIDED, LayoutId::Tall),
        Some(LayoutId::Row)
    );
    assert_eq!(
        suggest_layout(frame(1920, 1080), NOT_PROVIDED, LayoutId::Tall),
        None
    );
}

#[test]
fn an_unknown_size_never_makes_an_output_large() {
    for physical in [NOT_PROVIDED, IMPLAUSIBLE, UNSUPPORTED] {
        assert_eq!(
            classify_output(frame(7680, 4320), physical),
            OutputClass::Standard,
            "{physical:?}"
        );
    }
}
