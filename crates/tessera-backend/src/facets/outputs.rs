// SPDX-License-Identifier: GPL-3.0-or-later
//! The outputs facet and the pointer position read in the outputs' coordinate space.

use tessera_core::geometry::{CoordinateSpace, Point, RationalScale, Rect, Rotation};

use super::normalize::{NormalizedOutputGeometry, OutputProvenance, normalize_output_geometry};
use super::{OutputId, OutputInfo};
use crate::registry::BackendError;

/// Enumerates display outputs and provides stable identity lookup.
pub trait OutputEnumeration {
    /// Enumerates currently active or connected outputs.
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError>;

    /// Looks up one output by its stable identity.
    fn output_by_id(&self, output: OutputId) -> Result<Option<OutputInfo>, BackendError> {
        let all = self.outputs()?;
        Ok(all.into_iter().find(|info| info.output == output))
    }
}

/// Who guarantees that a window stays out of the reservations that
/// [`OutputGeometry::work_area`] leaves out.
///
/// Re-exported from `tessera_core` so adapters and the core share one type.
pub use tessera_core::WorkAreaSource;

/// Queries tiling area, fractional scale factor, and rotation for display outputs.
pub trait OutputGeometry {
    /// Usable tiling area of one output in logical desktop coordinates, taking
    /// panel struts and window manager reserved areas into account.
    ///
    /// When the window manager or compositor does not report a usable area for
    /// `output`, or when `output` is unknown or disconnected, returns a typed
    /// [`BackendError`]; an adapter never fabricates an arbitrary rectangle.
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError>;

    /// Whether the platform itself keeps every frame out of the reservations
    /// that `work_area` leaves out. Declared by every adapter at the binding;
    /// there is no default declaration.
    fn work_area_source(&self) -> WorkAreaSource;

    /// Output scale factor as an exact rational fraction (e.g. 1/1, 5/4, 3/2, 2/1).
    ///
    /// An adapter with no source for the scale reports the operation as
    /// unsupported: it never answers 1:1 for an output it cannot read.
    fn scale(&self, output: OutputId) -> Result<RationalScale, BackendError>;

    /// Output rotation/orientation.
    ///
    /// An adapter with no source for the rotation (no transform on the wire, no
    /// system call) reports the operation as unsupported: it never answers
    /// `Normal` for an output it cannot read, because a rotated monitor would be
    /// tiled as an upright one.
    fn rotation(&self, output: OutputId) -> Result<Rotation, BackendError>;

    /// Whether `output` shows the same windows on every workspace, so a workspace switch does not
    /// concern it. Only a platform that can keep workspaces off an output overrides it.
    fn spans_workspaces(&self, _output: OutputId) -> bool {
        false
    }

    /// Coordinate space for this output (origin, scale, rotation, bounds).
    ///
    /// A rotation the adapter cannot report stays unknown: the work area and scale
    /// are still reported, and the rotation is never assumed to be `Normal`.
    fn coordinate_space(&self, output: OutputId) -> Result<Option<CoordinateSpace>, BackendError> {
        let work = self.work_area(output)?;
        let scale = self.scale(output)?;
        let rotation = self.rotation(output).ok();
        Ok(Some(CoordinateSpace::from_output_with_rotation(
            work, scale, rotation,
        )))
    }

    /// This output's fresh reads, validated at the normalization boundary: the work area
    /// clipped to the output frame, and a scale or rotation the adapter cannot read left
    /// unavailable, never 1x or `Normal`. A work area that shares no area with the frame
    /// is a malformed read, never the whole output.
    fn normalized_geometry(
        &self,
        output: &OutputInfo,
    ) -> Result<NormalizedOutputGeometry, BackendError> {
        let work_area = self.work_area(output.output)?;
        normalize_output_geometry(
            output,
            work_area,
            self.scale(output.output).ok(),
            self.rotation(output.output).ok(),
            OutputProvenance::Fresh,
        )
        .map_err(|rejection| {
            BackendError::malformed(
                "work_area",
                format!("output {:?}: {rejection:?}", output.output),
            )
        })
    }
}

/// Reads where the pointer is.
///
/// The point is in the coordinate space the outputs use ([`crate::OutputInfo::frame`]), so a
/// caller finds the output holding it without any translation. The read is atomic and has no
/// effect on the session.
///
/// The facet is optional: an adapter that cannot tell where the pointer is (a compositor that
/// hides it from clients, say) reports the operation as unsupported through the default
/// [`crate::SessionDriver::pointer_position`], never as a point it made up.
pub trait PointerPosition {
    /// The pointer's position now.
    fn pointer(&self) -> Result<Point, BackendError>;
}
