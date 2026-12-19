// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::facets::normalize::physical_size_from_report;
use tessera_backend_test_support::assert_eq;
use tessera_core::geometry::{RationalScale, Rect};
use tessera_core::{PhysicalSize, PhysicalUnknown};

fn frame(width: u32, height: u32) -> Rect {
    Rect::new(0, 0, width, height).expect("frame")
}

#[test]
fn physical_size_a_desktop_monitor_is_reported_as_measured() {
    assert_eq!(
        physical_size_from_report(frame(1920, 1080), RationalScale::ONE, 527, 296),
        PhysicalSize::Reported {
            width_mm: 527,
            height_mm: 296
        }
    );
}

#[test]
fn physical_size_zero_millimetres_is_implausible() {
    for (width_mm, height_mm) in [(0, 0), (0, 296), (527, 0)] {
        assert_eq!(
            physical_size_from_report(frame(1920, 1080), RationalScale::ONE, width_mm, height_mm),
            PhysicalSize::Unknown(PhysicalUnknown::Implausible)
        );
    }
}

#[test]
fn physical_size_a_density_outside_50_to_600_ppi_is_implausible() {
    // 1920 px over 10 mm is ~4877 ppi; over 1600 mm (a projector) ~30 ppi.
    for (width_mm, height_mm) in [(10, 10), (1600, 900)] {
        assert_eq!(
            physical_size_from_report(frame(1920, 1080), RationalScale::ONE, width_mm, height_mm),
            PhysicalSize::Unknown(PhysicalUnknown::Implausible)
        );
    }
}

#[test]
fn physical_size_density_counts_device_pixels_through_the_scale() {
    // 1440 logical px at 2x is 2880 device px over 286 mm: ~256 ppi.
    let double = RationalScale::new(2, 1).expect("scale");
    assert_eq!(
        physical_size_from_report(frame(1440, 900), double, 286, 179),
        PhysicalSize::Reported {
            width_mm: 286,
            height_mm: 179
        }
    );
    // 3840 logical px at 2x over 286 mm is ~682 ppi.
    assert_eq!(
        physical_size_from_report(frame(3840, 2160), double, 286, 179),
        PhysicalSize::Unknown(PhysicalUnknown::Implausible)
    );
}

#[test]
fn physical_size_millimetres_follow_a_portrait_frame() {
    assert_eq!(
        physical_size_from_report(frame(1080, 1920), RationalScale::ONE, 527, 296),
        PhysicalSize::Reported {
            width_mm: 296,
            height_mm: 527
        }
    );
}
