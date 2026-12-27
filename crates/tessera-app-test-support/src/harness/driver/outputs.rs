// SPDX-License-Identifier: GPL-3.0-or-later
//! The fake backend's output and pointer facets.

use tessera_backend::{
    BackendError, BackendOperation, OutputEnumeration, OutputGeometry, OutputId, OutputInfo,
    PointerPosition, WorkAreaSource,
};
use tessera_core::geometry::{Point, Rect};

use super::super::snapshot;
use super::Driver;

impl OutputEnumeration for Driver {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        Ok(self
            .0
            .inventory
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(snapshot)
            .outputs)
    }
}

impl PointerPosition for Driver {
    fn pointer(&self) -> Result<Point, BackendError> {
        if *self.0.faults.fail_pointer_read.lock().unwrap() {
            return Err(BackendError::protocol(
                BackendOperation::PointerRead,
                "mock pointer read refused",
            ));
        }
        (*self.0.pointer.lock().unwrap()).ok_or_else(|| {
            tessera_backend::unsupported_operation(
                BackendOperation::PointerRead,
                tessera_backend::UnsupportedReason::NotImplemented,
            )
        })
    }
}

impl OutputGeometry for Driver {
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        if let Some(area) = self.0.work_areas.lock().unwrap().get(&output) {
            return Ok(*area);
        }
        if let Some(area) = self.0.own_work_areas.lock().unwrap().get(&output) {
            return Ok(*area);
        }
        let frame = OutputEnumeration::outputs(self)?
            .iter()
            .find(|info| info.output == output)
            .and_then(|info| info.frame)
            .ok_or_else(|| tessera_backend::unknown_output(output))?;
        self.0.own_work_areas.lock().unwrap().insert(output, frame);
        Ok(frame)
    }

    fn scale(
        &self,
        output: OutputId,
    ) -> Result<tessera_core::geometry::RationalScale, BackendError> {
        Ok(self
            .0
            .scales
            .lock()
            .unwrap()
            .get(&output)
            .copied()
            .unwrap_or(tessera_core::geometry::RationalScale::ONE))
    }

    /// The fake reports an upright output: the default refuses an unreadable
    /// rotation, and native placements refuse an unknown one.
    fn rotation(
        &self,
        _output: OutputId,
    ) -> Result<tessera_core::geometry::Rotation, BackendError> {
        Ok(tessera_core::geometry::Rotation::Normal)
    }

    fn work_area_source(&self) -> WorkAreaSource {
        *self.0.work_area_source.lock().unwrap()
    }

    fn spans_workspaces(&self, output: OutputId) -> bool {
        self.0.spanning.lock().unwrap().contains(&output)
    }
}
