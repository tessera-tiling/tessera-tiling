// SPDX-License-Identifier: GPL-3.0-or-later
//! Monitors: which one holds a frame, how physical monitors are placed next to each
//! other in logical space, and where the layout and the HUD go.

use std::convert::TryFrom;

use super::edges::Edges;
use super::{CoordinateError, Point, RationalScale, Rect, quantize_rational, rect_edges};

/// A monitor as an adapter reads it: a stable key, its bounds, and whether it is the primary.
///
/// `key` breaks every tie, so an answer never depends on enumeration order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MonitorBounds {
    pub key: u64,
    pub bounds: Rect,
    pub primary: bool,
}

fn area(rect: Rect) -> u64 {
    u64::from(rect.width()) * u64::from(rect.height())
}

fn overlap_area(a: Rect, b: Rect) -> u64 {
    a.intersection(b).map_or(0, area)
}

/// The index of the monitor with the largest overlap with `target`.
///
/// An overlap tie goes to the smallest key. A target that overlaps no monitor goes to the
/// primary, else to the first monitor. `None` only when `monitors` is empty.
pub fn monitor_for(target: Rect, monitors: &[MonitorBounds]) -> Option<usize> {
    (0..monitors.len())
        .map(|i| (overlap_area(target, monitors[i].bounds), i))
        .filter(|&(overlap, _)| overlap > 0)
        .min_by_key(|&(overlap, i)| (std::cmp::Reverse(overlap), monitors[i].key))
        .map(|(_, i)| i)
        .or_else(|| monitors.iter().position(|m| m.primary))
        .or_else(|| (!monitors.is_empty()).then_some(0))
}

/// The index of the monitor that holds the center of `frame`, else the one with the largest
/// overlap (a tie goes to the smallest key, and no overlap at all to the smallest key).
///
/// `None` only when `monitors` is empty.
pub fn monitor_for_observed(frame: Rect, monitors: &[MonitorBounds]) -> Option<usize> {
    let edges = Edges::from(frame);
    let center = Point::new(
        i32::try_from((i64::from(edges.left) + i64::from(edges.right)) / 2).unwrap_or(edges.left),
        i32::try_from((i64::from(edges.top) + i64::from(edges.bottom)) / 2).unwrap_or(edges.top),
    );
    monitors
        .iter()
        .position(|m| m.bounds.contains_point(center))
        .or_else(|| {
            (0..monitors.len()).min_by_key(|&i| {
                (
                    std::cmp::Reverse(overlap_area(frame, monitors[i].bounds)),
                    monitors[i].key,
                )
            })
        })
}

/// A monitor to place on the shared logical desktop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LayoutMonitor {
    pub monitor: MonitorBounds,
    /// Physical pixels to logical units on this monitor.
    pub scale: RationalScale,
}

/// The logical origin given to the monitor at `index` of the input of [`place_layout`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlacedOrigin {
    pub index: usize,
    pub origin: Point,
}

/// Why a set of monitors has no layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum LayoutError {
    #[error("logical origin overflow")]
    Overflow,
    #[error("monitor does not touch the desktop; gaps are unsupported")]
    Unanchored,
    #[error("invalid monitor scale: {0}")]
    Scale(#[from] CoordinateError),
}

/// Whether two physical rectangles share an edge segment of positive length.
fn shares_edge(a: Rect, b: Rect) -> bool {
    let (al, at, ar, ab) = rect_edges(a);
    let (bl, bt, br, bb) = rect_edges(b);
    let vertical_overlap = at.max(bt) < ab.min(bb);
    let horizontal_overlap = al.max(bl) < ar.min(br);
    let x_touch = ar == bl || br == al;
    let y_touch = ab == bt || bb == at;
    (vertical_overlap && x_touch) || (horizontal_overlap && y_touch)
}

/// Whether two physical rectangles share a corner point (used only when no edge contact exists).
fn shares_corner(a: Rect, b: Rect) -> bool {
    let (al, at, ar, ab) = rect_edges(a);
    let (bl, bt, br, bb) = rect_edges(b);
    (ar == bl || br == al) && (ab == bt || bb == at)
}

/// Physical distance to logical units, rounding half away from zero.
fn to_logical(physical: i64, scale: RationalScale) -> Result<i64, LayoutError> {
    let scaled = physical
        .checked_mul(i64::from(scale.denominator()))
        .ok_or(LayoutError::Overflow)?;
    Ok(quantize_rational(scaled, i64::from(scale.numerator()))?)
}

/// The logical origin of `b`, given `a` at `origin_a`, when the two monitors touch.
///
/// Each axis is anchored by the physical edge where `b` meets `a`. A shared edge keeps its
/// logical position, and the offset along the edge uses `b`'s own scale. A corner contact
/// anchors `b` at the corresponding corner of `a` in logical units, so the two frames meet
/// without overlap.
fn attach(
    origin_a: (i64, i64),
    (a, scale_a): (Rect, RationalScale),
    (b, scale_b): (Rect, RationalScale),
) -> Result<(i64, i64), LayoutError> {
    let (ax, ay) = origin_a;
    let (al, at, ar, ab) = rect_edges(a);
    let (bl, bt, br, bb) = rect_edges(b);
    let x = if ar == bl {
        ax + to_logical(i64::from(a.width()), scale_a)?
    } else if br == al {
        ax - to_logical(i64::from(b.width()), scale_b)?
    } else {
        ax + to_logical(bl - al, scale_b)?
    };
    let y = if ab == bt {
        ay + to_logical(i64::from(a.height()), scale_a)?
    } else if bb == at {
        ay - to_logical(i64::from(b.height()), scale_b)?
    } else {
        debug_assert!(
            at.max(bt) < ab.min(bb),
            "touching monitors share an edge or a corner"
        );
        ay + to_logical(bt - at, scale_b)?
    };
    Ok((x, y))
}

/// Places monitors on one logical desktop, each with an origin derived from physical adjacency.
///
/// - The primary monitor's origin is logical `(0, 0)`. Without a primary, the first monitor in
///   `(top, left, key)` order takes that role.
/// - A monitor that shares a physical edge with a placed monitor goes where the shared edge is
///   at the same logical position on both sides: no overlap and no gap. The offset along the
///   edge uses the new monitor's own scale and is quantized once, so nothing drifts.
/// - Edge contacts are searched across all unplaced monitors before any corner contact, so a
///   monitor that shares an edge is never anchored to an earlier monitor's corner.
/// - A monitor that touches no placed monitor is rejected: a gap has no defined logical origin.
///
/// The result lists every monitor in `(top, left, key)` order, so enumeration order does not
/// matter. No monitors give an empty result.
///
/// # Errors
/// Returns [`LayoutError`] for a gap, a coordinate overflow, or a scale that does not convert.
pub fn place_layout(monitors: &[LayoutMonitor]) -> Result<Vec<PlacedOrigin>, LayoutError> {
    let mut order: Vec<usize> = (0..monitors.len()).collect();
    order.sort_by_key(|&i| {
        let m = &monitors[i].monitor;
        (m.bounds.y(), m.bounds.x(), m.key)
    });
    let Some(root) = order
        .iter()
        .copied()
        .find(|&i| monitors[i].monitor.primary)
        .or_else(|| order.first().copied())
    else {
        return Ok(Vec::new());
    };

    let mut placed: Vec<(usize, (i64, i64))> = vec![(root, (0, 0))];
    while placed.len() < monitors.len() {
        let contacts: [fn(Rect, Rect) -> bool; 2] = [shares_edge, shares_corner];
        let attached = contacts.into_iter().find_map(|touches| {
            order.iter().copied().find_map(|j| {
                if placed.iter().any(|(i, _)| *i == j) {
                    return None;
                }
                placed.iter().find_map(|&(i, origin_i)| {
                    touches(monitors[i].monitor.bounds, monitors[j].monitor.bounds)
                        .then_some((j, i, origin_i))
                })
            })
        });
        let Some((j, i, origin_i)) = attached else {
            return Err(LayoutError::Unanchored);
        };
        let origin = attach(
            origin_i,
            (monitors[i].monitor.bounds, monitors[i].scale),
            (monitors[j].monitor.bounds, monitors[j].scale),
        )?;
        placed.push((j, origin));
    }

    order
        .iter()
        .map(|&index| {
            let &(_, (x, y)) = placed
                .iter()
                .find(|(k, _)| *k == index)
                .ok_or(LayoutError::Overflow)?;
            Ok(PlacedOrigin {
                index,
                origin: Point::new(
                    i32::try_from(x).map_err(|_| LayoutError::Overflow)?,
                    i32::try_from(y).map_err(|_| LayoutError::Overflow)?,
                ),
            })
        })
        .collect()
}

/// Stable per-monitor names: the reported name, made unique.
///
/// Monitors that report the same name (mirror or clone modes) get a `#<N>` suffix ordered by
/// `(top, left, id)`, so identical layouts produce identical names. An empty name is
/// `DISPLAY`. A monitor with a name of its own keeps it unchanged.
pub fn disambiguate_monitor_names(
    monitors: &[(u64, &str, Point)],
) -> std::collections::HashMap<u64, String> {
    let mut groups: std::collections::HashMap<&str, Vec<&(u64, &str, Point)>> =
        std::collections::HashMap::new();
    for monitor in monitors {
        let name = if monitor.1.is_empty() {
            "DISPLAY"
        } else {
            monitor.1
        };
        groups.entry(name).or_default().push(monitor);
    }
    let mut names = std::collections::HashMap::with_capacity(monitors.len());
    for (name, mut list) in groups {
        if let [only] = list.as_slice() {
            names.insert(only.0, name.to_string());
            continue;
        }
        list.sort_by_key(|m| (m.2.y, m.2.x, m.0));
        for (index, m) in list.into_iter().enumerate() {
            names.insert(m.0, format!("{name}#{}", index + 1));
        }
    }
    names
}

/// The place a layout in force belongs to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LayoutPlace {
    /// A workspace numbered from zero, with the name the backend gave it.
    Workspace { index: u32, name: Option<String> },
    /// The focused monitor, by its label.
    Monitor(String),
}

/// Chooses the place the layout in force belongs to: the current workspace
/// when the backend enumerates them, the focused monitor otherwise.
pub fn layout_place(
    enumerates_workspaces: bool,
    workspace: u32,
    workspace_names: &[String],
    focused_monitor_name: Option<&str>,
) -> Option<LayoutPlace> {
    if enumerates_workspaces {
        return Some(LayoutPlace::Workspace {
            index: workspace,
            name: workspace_names.get(workspace as usize).cloned(),
        });
    }
    focused_monitor_name.map(|name| LayoutPlace::Monitor(name.to_owned()))
}
/// One connected output considered for HUD placement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HudOutput {
    pub id: Option<crate::model::OutputId>,
    pub frame: Rect,
    pub work_area: Rect,
    pub focused: bool,
    pub primary: bool,
}

/// Chooses the work area where the HUD appears: the output holding the active
/// window's centre, else the output holding the pointer, else the focused
/// output, else the primary output, else the first connected output.
///
/// At every step, outputs too small for `card` or showing a window whose placement class is
/// fullscreen are skipped. `windows` gives the output and class of each window on the active
/// workspace. Returns `None` when no eligible output remains.
pub fn hud_origin(
    outputs: &[HudOutput],
    windows: impl IntoIterator<Item = (crate::model::OutputId, crate::rules::WindowPlacementClass)>,
    active_window: Option<Rect>,
    pointer: Option<Point>,
    card: Option<(u32, u32)>,
) -> Option<Rect> {
    let fullscreen_outputs: Vec<crate::model::OutputId> = windows
        .into_iter()
        .filter(|(_, class)| *class == crate::rules::WindowPlacementClass::Fullscreen)
        .map(|(output, _)| output)
        .collect();

    let eligible: Vec<&HudOutput> = outputs
        .iter()
        .filter(|output| {
            let fits = card.is_none_or(|(width, height)| {
                output.work_area.width() >= width && output.work_area.height() >= height
            });
            let blocked = output.id.is_some_and(|id| fullscreen_outputs.contains(&id));
            fits && !blocked
        })
        .collect();

    let holding = |point: Point| {
        eligible
            .iter()
            .find(|output| output.frame.contains_point(point))
            .map(|output| output.work_area)
    };

    active_window
        .and_then(|window| {
            holding(Point::new(
                window.x().saturating_add_unsigned(window.width() / 2),
                window.y().saturating_add_unsigned(window.height() / 2),
            ))
        })
        .or_else(|| pointer.and_then(holding))
        .or_else(|| {
            eligible
                .iter()
                .find(|output| output.focused)
                .map(|output| output.work_area)
        })
        .or_else(|| {
            eligible
                .iter()
                .find(|output| output.primary)
                .map(|output| output.work_area)
        })
        .or_else(|| eligible.first().map(|output| output.work_area))
}

#[cfg(test)]
mod layout_place_tests {
    use super::{LayoutPlace, layout_place};

    #[test]
    fn layout_place_prefers_workspace_then_focused_monitor() {
        let names = ["a".to_owned()];
        assert_eq!(
            layout_place(true, 1, &names, Some("M")),
            Some(LayoutPlace::Workspace {
                index: 1,
                name: None
            })
        );
        assert_eq!(
            layout_place(true, 0, &names, None),
            Some(LayoutPlace::Workspace {
                index: 0,
                name: Some("a".into())
            })
        );
        assert_eq!(
            layout_place(false, 0, &names, Some("M")),
            Some(LayoutPlace::Monitor("M".into()))
        );
        assert_eq!(layout_place(false, 0, &names, None), None);
    }
}
