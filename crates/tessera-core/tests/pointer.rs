// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;

#[test]
fn frame_center_uses_signed_root_coordinates_and_wide_arithmetic() {
    assert_eq!(
        Rect::new(-1920, -1080, 1920, 1080).unwrap().center(),
        (-960, -540)
    );
    assert_eq!(
        Rect::new(i32::MAX, 0, u32::MAX, 1).unwrap().center(),
        (i64::from(i32::MAX) + i64::from(u32::MAX) / 2, 0)
    );
}
