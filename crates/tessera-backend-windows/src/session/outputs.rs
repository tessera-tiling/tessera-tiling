// SPDX-License-Identifier: GPL-3.0-or-later
//! Output enumeration, work areas and scale.

use tessera_backend::BackendError;
use tessera_backend::facets::{
    OutputEnumeration, OutputGeometry, OutputId, OutputInfo, WorkAreaSource,
};
use tessera_core::geometry::Rect;

use crate::client::Win32Client;
use crate::session::WindowsUser32Session;
use crate::session::geometry::output_info;
use crate::types::disambiguate_monitor_keys;

impl<C: Win32Client + 'static> OutputEnumeration for WindowsUser32Session<C> {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        let layout = self.desktop_layout()?;
        Ok(layout.placed().iter().map(output_info).collect())
    }
}

impl<C: Win32Client + 'static> OutputGeometry for WindowsUser32Session<C> {
    fn rotation(
        &self,
        _output: tessera_backend::OutputId,
    ) -> Result<tessera_core::geometry::Rotation, tessera_backend::BackendError> {
        Err(tessera_backend::unsupported_operation(
            tessera_backend::BackendOperation::OutputGeometryRead,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }
    fn work_area_source(&self) -> WorkAreaSource {
        // Windows has no recorded strut-clamping behaviour of its own; declared
        // conservatively so Tessera keeps frames out of reserved edges itself.
        WorkAreaSource::TesseraComputedFromReservations
    }
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        let layout = self.desktop_layout()?;
        let placed = layout
            .placed()
            .iter()
            .find(|p| p.output == output)
            .ok_or_else(|| tessera_backend::unknown_output(output))?;
        placed.logical_rect(placed.monitor.work_area)
    }

    fn scale(
        &self,
        output: OutputId,
    ) -> Result<tessera_core::geometry::RationalScale, BackendError> {
        let monitors = self.cached_or_enum_monitors()?;
        let id_map = disambiguate_monitor_keys(&monitors);
        let m = monitors
            .into_iter()
            .find(|m| id_map.get(&m.monitor_id).copied() == Some(output))
            .ok_or_else(|| tessera_backend::unknown_output(output))?;
        m.scale()
    }

    fn coordinate_space(
        &self,
        output: OutputId,
    ) -> Result<Option<tessera_core::geometry::CoordinateSpace>, BackendError> {
        let layout = self.desktop_layout()?;
        let placed = layout
            .placed()
            .iter()
            .find(|p| p.output == output)
            .ok_or_else(|| tessera_backend::unknown_output(output))?;
        let m = &placed.monitor;
        let scale = m.scale()?;
        let logical_work = placed.logical_rect(m.work_area)?;
        let phys_work = m
            .work_area
            .to_rect()
            .ok_or_else(|| BackendError::malformed("work_area", "empty physical work area"))?;
        // Same origin and physical size as before; the rotation is left unknown because the
        // monitor record carries none (`rotation` is unsupported), never an invented `Normal`.
        let bounds = Rect::new(
            logical_work.x(),
            logical_work.y(),
            phys_work.width(),
            phys_work.height(),
        )
        .ok_or_else(|| BackendError::malformed("work_area", "empty physical work area"))?;
        Ok(Some(
            tessera_core::geometry::CoordinateSpace::from_output_with_rotation(bounds, scale, None),
        ))
    }
}
