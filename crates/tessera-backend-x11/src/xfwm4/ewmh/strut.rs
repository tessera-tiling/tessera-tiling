// SPDX-License-Identifier: GPL-3.0-or-later
//! EWMH struts: decoding `_NET_WM_STRUT_PARTIAL` / `_NET_WM_STRUT` and handing them to the core
//! as reservations.

use crate::xfwm4::randr::MonitorGeometry;
use tessera_core::geometry::{EdgeBand, EdgeReservation, Rect};

/// Decode a 32-bit EWMH strut partial record. The twelve CARDINALs are
/// left/right/top/bottom, then start/end pairs for each edge.
pub fn parse_strut_partial(bytes: &[u8]) -> Option<[u32; 12]> {
    if bytes.len() != 48 {
        return None;
    }
    let mut result = [0; 12];
    let (words, _) = bytes.as_chunks::<4>();
    for (slot, word) in result.iter_mut().zip(words) {
        *slot = u32::from_ne_bytes(*word);
    }
    Some(result)
}

/// Expand a legacy four-CARDINAL strut to full-root half-open ranges.
pub fn parse_strut(bytes: &[u8], root: MonitorGeometry) -> Option<[u32; 12]> {
    if bytes.len() != 16 {
        return None;
    }
    let (words, _) = bytes.as_chunks::<4>();
    let values = [0, 1, 2, 3].map(|i| u32::from_ne_bytes(words[i]));
    let end_x = root.width;
    let end_y = root.height;
    if end_x == 0 || end_y == 0 {
        return None;
    }
    Some([
        values[0], values[1], values[2], values[3], 0, end_y, 0, end_y, 0, end_x, 0, end_x,
    ])
}

/// Prefer a valid partial strut; fall back to legacy only when partial is absent.
///
/// Validation against `root` (xfwm4-4.20.0 `clientValidateNetStrut`) happens
/// once, in `dock_reservations`.
pub fn parse_dock_strut(
    partial: Option<(&[u8], u8)>,
    legacy: Option<(&[u8], u8)>,
    root: MonitorGeometry,
) -> Option<[u32; 12]> {
    match partial {
        Some((bytes, format)) => (format == 32).then(|| parse_strut_partial(bytes)).flatten(),
        None => legacy
            .and_then(|(bytes, format)| (format == 32).then(|| parse_strut(bytes, root)).flatten()),
    }
}

fn rect_of(geometry: MonitorGeometry) -> Option<Rect> {
    Rect::new(geometry.x, geometry.y, geometry.width, geometry.height)
}

/// One strut as the core reservation it stands for; the core drops the edges that span `root`.
fn reservation(strut: [u32; 12], root: Rect, owner: Option<Rect>) -> EdgeReservation {
    let [
        left_width,
        right_width,
        top_height,
        bottom_height,
        left_start_y,
        left_end_y,
        right_start_y,
        right_end_y,
        top_start_x,
        top_end_x,
        bottom_start_x,
        bottom_end_x,
    ] = strut;
    let band = |depth, start, end| EdgeBand { depth, start, end };
    EdgeReservation {
        left: band(left_width, left_start_y, left_end_y),
        right: band(right_width, right_start_y, right_end_y),
        top: band(top_height, top_start_x, top_end_x),
        bottom: band(bottom_height, bottom_start_x, bottom_end_x),
        owner,
    }
    .within(root)
}

/// One dock/panel that publishes `_NET_WM_STRUT_PARTIAL`, with the root-space
/// rectangle it actually occupies when that is known.
///
/// EWMH struts are measured from the root edge, so on a multi-monitor desktop
/// a strut alone cannot say *which* monitor the panel sits on. The dock frame
/// disambiguates: a strut only applies to monitors the dock overlaps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DockStrut {
    pub strut: [u32; 12],
    /// Dock frame in root coordinates; `None` falls back to range-only
    /// intersection (the plain EWMH interpretation).
    pub frame: Option<MonitorGeometry>,
}

/// The core reservations of `docks`. A dock whose frame is empty occupies no monitor, so it is
/// left out.
pub fn dock_reservations(docks: &[DockStrut], root: MonitorGeometry) -> Vec<EdgeReservation> {
    let Some(root) = rect_of(root) else {
        return Vec::new();
    };
    docks
        .iter()
        .filter_map(|dock| {
            let owner = match dock.frame {
                Some(frame) => Some(rect_of(frame)?),
                None => None,
            };
            Some(reservation(dock.strut, root, owner))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_core::geometry::work_area;

    #[test]
    fn partial_strut_parser_rejects_malformed_data() {
        let mut bytes = vec![];
        for value in [0, 0, 40, 0, 0, 0, 0, 0, 100, 500, 0, 0] {
            bytes.extend_from_slice(&value_u32(value));
        }
        let parsed = parse_strut_partial(&bytes).unwrap();
        let geometry = MonitorGeometry {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let docks = [DockStrut {
            strut: parsed,
            frame: None,
        }];
        let area = work_area(
            rect_of(geometry).unwrap(),
            rect_of(geometry).unwrap(),
            &dock_reservations(&docks, geometry),
        )
        .unwrap();
        assert_eq!(area, Rect::new(0, 40, 1920, 1040).unwrap());
        assert!(parse_strut_partial(&[0; 47]).is_none());
    }

    #[test]
    fn root_measured_strut_only_insets_the_monitor_it_reaches() {
        // xrandr normalizes the root origin to 0, so a monitor's origin is never negative.
        let root = MonitorGeometry {
            x: 0,
            y: 0,
            width: 3840,
            height: 1080,
        };
        let first = MonitorGeometry {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let second = MonitorGeometry {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
        };
        // A 100px left strut measured from the root edge, spanning the full height.
        let strut = [100, 0, 0, 0, 0, 1080, 0, 0, 0, 0, 0, 0];
        let reservations = dock_reservations(&[DockStrut { strut, frame: None }], root);
        assert_eq!(
            work_area(
                rect_of(first).unwrap(),
                rect_of(root).unwrap(),
                &reservations
            ),
            Rect::new(100, 0, 1820, 1080)
        );
        // It never reaches the second monitor (origin != 0), which stays untouched.
        assert_eq!(
            work_area(
                rect_of(second).unwrap(),
                rect_of(root).unwrap(),
                &reservations
            ),
            Rect::new(1920, 0, 1920, 1080)
        );
    }

    #[test]
    fn dock_reservations_discard_degenerate_cardinals() {
        let root = MonitorGeometry {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let mut partial = Vec::new();
        for value in [1920, 20, 30, 40, 0, 1079, 0, 1079, 0, 1919, 0, 1919] {
            partial.extend_from_slice(&value_u32(value));
        }
        let strut = parse_dock_strut(Some((&partial, 32)), None, root).unwrap();
        let reservation = &dock_reservations(&[DockStrut { strut, frame: None }], root)[0];
        assert_eq!((reservation.left.depth, reservation.right.depth), (0, 20));
        assert_eq!((reservation.top.depth, reservation.bottom.depth), (30, 40));
    }

    fn value_u32(value: u32) -> [u8; 4] {
        value.to_ne_bytes()
    }
}
