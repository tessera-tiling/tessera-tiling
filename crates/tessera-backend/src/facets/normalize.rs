// SPDX-License-Identifier: GPL-3.0-or-later
//! Normalization boundary between adapter acquisition and layout consumption.
//!
//! Adapters acquire raw output geometry from platform protocols; this module
//! validates and stamps provenance before the values reach the tiling core.
//! Layout never sees unvalidated adapter output.
//!
//! Validation is neutral: it rejects malformed bounds and work areas that do
//! not intersect their output frame. A work area that partially leaves its
//! frame is clipped to the frame — the in-frame part is the only area a frame
//! can occupy — and values are never otherwise transformed or "fix"ed.

use tessera_core::geometry::{RationalScale, Rect, Rotation};
pub use tessera_core::{OutputProvenance, PhysicalSize, PhysicalUnknown};

use super::{OutputId, OutputInfo};

/// Why a raw output geometry value was rejected at the normalization boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputGeometryRejection {
    /// The work area has zero width or height.
    EmptyBounds,
    /// The work area shares no area with the output frame: it is disjoint or
    /// only touches a frame edge.
    NoIntersectionWithFrame,
}

/// A validated output geometry bundle ready for layout consumption.
///
/// Built only through [`normalize_output_geometry`]; cannot be constructed
/// directly, so layout can trust every value the getters return.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NormalizedOutputGeometry {
    output: OutputId,
    work_area: Rect,
    scale: Option<RationalScale>,
    rotation: Option<Rotation>,
    provenance: OutputProvenance,
}

impl NormalizedOutputGeometry {
    fn new(
        output: OutputId,
        work_area: Rect,
        scale: Option<RationalScale>,
        rotation: Option<Rotation>,
        provenance: OutputProvenance,
    ) -> Self {
        Self {
            output,
            work_area,
            scale,
            rotation,
            provenance,
        }
    }

    pub const fn output(&self) -> OutputId {
        self.output
    }

    /// The usable tiling area, clipped to the output frame.
    pub const fn work_area(&self) -> Rect {
        self.work_area
    }

    /// The exact scale the adapter read, or `None` when it has no scale
    /// source. `None` is an unread scale; it never collapses to 1×.
    /// `Some(`[`RationalScale::ONE`]`)` is a read 1×.
    pub const fn scale(&self) -> Option<RationalScale> {
        self.scale
    }

    /// The read rotation, or `None` when the adapter cannot report one.
    pub const fn rotation(&self) -> Option<Rotation> {
        self.rotation
    }

    pub const fn provenance(&self) -> OutputProvenance {
        self.provenance
    }
}

/// Validates raw adapter output geometry against the normalization boundary
/// rules and clips the work area to the output frame.
///
/// Returns the frame-clipped work area: the in-frame part is the only area a
/// frame can occupy, so a work area that overflows its frame keeps its
/// trusted part instead of failing the whole output. A work area that shares
/// no area with its frame is rejected. The caller decides whether to drop a
/// rejected output, use a stale fallback, or report an error. This function
/// never fabricates values.
pub fn validate_output_geometry(
    output: &OutputInfo,
    work_area: Rect,
) -> Result<Rect, OutputGeometryRejection> {
    // Empty bounds are already rejected by Rect::new, but double-check since
    // adapters may construct Rect through unsafe paths or future API changes.
    if work_area.width() == 0 || work_area.height() == 0 {
        return Err(OutputGeometryRejection::EmptyBounds);
    }

    // Clip to the output frame when known; edge-only contact is not an
    // intersection and leaves no usable area.
    if let Some(frame) = output.frame {
        return work_area
            .intersection(frame)
            .ok_or(OutputGeometryRejection::NoIntersectionWithFrame);
    }

    Ok(work_area)
}

/// Normalizes raw adapter output geometry into a layout-safe bundle.
///
/// Combines validation and provenance stamping in one step. The caller passes
/// the provenance it determined from its read cycle (`Fresh` for a successful
/// read, `Stale` for a last-known fallback). `scale` is `None` when the
/// adapter has no scale source: an unread scale stays unavailable and never
/// collapses to 1×.
pub fn normalize_output_geometry(
    output: &OutputInfo,
    work_area: Rect,
    scale: Option<RationalScale>,
    rotation: Option<Rotation>,
    provenance: OutputProvenance,
) -> Result<NormalizedOutputGeometry, OutputGeometryRejection> {
    let work_area = validate_output_geometry(output, work_area)?;
    Ok(NormalizedOutputGeometry::new(
        output.output,
        work_area,
        scale,
        rotation,
        provenance,
    ))
}

/// Lowest pixel density, in pixels per inch, a reported physical size may imply.
pub const MIN_PLAUSIBLE_PPI: u64 = 50;
/// Highest pixel density, in pixels per inch, a reported physical size may imply.
pub const MAX_PLAUSIBLE_PPI: u64 = 600;

/// Checks a platform-reported physical size against the output's frame.
///
/// `frame` is the logical output frame and `scale` the factor from logical to
/// device pixels. The millimetres are turned to follow the frame's
/// orientation. A zero side, or a density outside
/// [`MIN_PLAUSIBLE_PPI`]..=[`MAX_PLAUSIBLE_PPI`] on either axis, is
/// [`PhysicalUnknown::Implausible`]; the value is never corrected.
pub fn physical_size_from_report(
    frame: Rect,
    scale: RationalScale,
    width_mm: u32,
    height_mm: u32,
) -> PhysicalSize {
    let implausible = PhysicalSize::Unknown(PhysicalUnknown::Implausible);
    if width_mm == 0 || height_mm == 0 {
        return implausible;
    }
    let (width_mm, height_mm) = if (frame.height() > frame.width()) == (height_mm > width_mm) {
        (width_mm, height_mm)
    } else {
        (height_mm, width_mm)
    };
    // ppi = logical_px * numerator / denominator * 25.4 / mm, kept in integers.
    let plausible = |logical_px: u32, mm: u32| {
        let scaled = u64::from(logical_px) * u64::from(scale.numerator()) * 254;
        let divisor = u64::from(scale.denominator()) * u64::from(mm) * 10;
        (MIN_PLAUSIBLE_PPI * divisor..=MAX_PLAUSIBLE_PPI * divisor).contains(&scaled)
    };
    if plausible(frame.width(), width_mm) && plausible(frame.height(), height_mm) {
        PhysicalSize::Reported {
            width_mm,
            height_mm,
        }
    } else {
        implausible
    }
}
