// SPDX-License-Identifier: GPL-3.0-or-later
//! Output cases: enumeration, watching, identity and rotation.

use super::{ContractFixture, ContractSubject};
use tessera_backend::facets::{OutputEnumeration, OutputGeometry, OutputId, WorkAreaSource};
use tessera_backend::registry::BackendError;
use tessera_backend::{OutputHandle, OutputInfo};
use tessera_core::geometry::{Rect, Rotation};

use super::fakes::FacetDriver;

pub(super) fn outputs_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let (Some(enumeration), Some(geometry)) = (subject.output_enumeration, subject.output_geometry)
    else {
        return vec!["outputs.operation-missing".to_owned()];
    };
    output_violations(enumeration, geometry, fixture)
}

/// Output changes are served through the event stream, which must answer.
pub(super) fn output_watch_case(
    subject: &ContractSubject<'_>,
    _fixture: &ContractFixture,
) -> Vec<String> {
    let Some(driver) = subject.driver else {
        return vec!["outputs.operation-missing".to_owned()];
    };
    driver
        .events()
        .err()
        .iter()
        .map(|error| format!("outputs.watch-failed: {error}"))
        .collect()
}

/// Outputs must be enumerable, stable, carry the frames the platform holds, and expose a tiling
/// area inside that frame; an unknown output must fail instead of inventing one.
pub fn output_violations(
    enumeration: &dyn OutputEnumeration,
    geometry: &dyn OutputGeometry,
    fixture: &ContractFixture,
) -> Vec<String> {
    let mut found = Vec::new();
    let listed = match enumeration.outputs() {
        Ok(listed) => listed,
        Err(error) => return vec![format!("outputs.list-failed: {error}")],
    };
    if listed.is_empty() {
        found.push("outputs.none-reported".to_owned());
    }
    let mut unique = listed.clone();
    unique.sort_by_key(|info| info.output);
    unique.dedup_by_key(|info| info.output);
    if unique.len() != listed.len() {
        found.push("outputs.duplicate-identities".to_owned());
    }
    for info in &listed {
        let Some(frame) = info.frame else {
            found.push(format!("outputs.no-frame: {}", info.output.raw()));
            continue;
        };
        if info.name.is_empty() {
            found.push(format!("outputs.unnamed: {}", info.output.raw()));
        }
        match geometry.work_area(info.output) {
            Ok(area) => {
                if area.width() == 0 || area.height() == 0 {
                    found.push(format!("outputs.empty-work-area: {}", info.output.raw()));
                }
                if area.intersection(frame) != Some(area) {
                    found.push(format!(
                        "outputs.work-area-outside-frame: {}",
                        info.output.raw()
                    ));
                }
            }
            Err(error) => found.push(format!(
                "outputs.work-area-failed: {}: {error}",
                info.output.raw()
            )),
        }
    }
    match geometry.work_area(fixture.unknown_output) {
        Err(_) => {}
        Ok(area) => found.push(format!(
            "outputs.unknown-output-accepted: {}x{}",
            area.width(),
            area.height()
        )),
    }
    match &fixture.native.output_frames {
        None => found.push("outputs.frame-not-judged: no native output frames".to_owned()),
        Some(native) => {
            let key = |frame: &Rect| (frame.x(), frame.y(), frame.width(), frame.height());
            let mut reported: Vec<Rect> = listed
                .iter()
                .filter(|info| info.connected)
                .filter_map(|info| info.frame)
                .collect();
            let mut native = native.clone();
            reported.sort_by_key(key);
            native.sort_by_key(key);
            if reported != native {
                found.push(format!(
                    "outputs.frame-misreported: native {native:?}, listed {reported:?}"
                ));
            }
        }
    }
    match enumeration.outputs() {
        Ok(again) if again == listed => {}
        Ok(_) => found.push("outputs.unstable-inventory".to_owned()),
        Err(error) => found.push(format!("outputs.list-failed: {error}")),
    }
    found
}

/// An output whose rotation the adapter has no source for reports it as
/// unsupported, never as `Normal`.
///
/// `output` is one the adapter lists but whose wire or system data carries no
/// transform. Both `rotation` and the rotation of `coordinate_space` must stay
/// unknown while the work area and scale are still reported.
pub fn unreported_rotation_violations(
    geometry: &dyn OutputGeometry,
    output: OutputId,
) -> Vec<String> {
    rotation_violations(geometry, output, None)
}

/// The rotation an adapter reports for `output` is the one its native data carries: the same
/// value through `rotation` and `coordinate_space` when `native` names one, and unsupported
/// (never an invented `Normal`) when the native data carries none.
pub fn rotation_violations(
    geometry: &dyn OutputGeometry,
    output: OutputId,
    native: Option<Rotation>,
) -> Vec<String> {
    let mut found = Vec::new();
    match (native, geometry.rotation(output)) {
        (None, Err(BackendError::UnsupportedOperation { .. })) => {}
        (None, Ok(rotation)) => found.push(format!("rotation.invented: {rotation:?}")),
        (None, Err(error)) => found.push(format!("rotation.not-unsupported: {error}")),
        (Some(expected), Ok(rotation)) if rotation == expected => {}
        (Some(expected), Ok(rotation)) => found.push(format!(
            "rotation.misreported: native {expected:?}, reported {rotation:?}"
        )),
        (Some(expected), Err(error)) => {
            found.push(format!("rotation.unread: native {expected:?}: {error}"));
        }
    }
    match geometry.coordinate_space(output) {
        Ok(Some(space)) => match (native, space.rotation()) {
            (None, Some(rotation)) => {
                found.push(format!("rotation.invented-in-space: {rotation:?}"));
            }
            (Some(expected), reported) if reported != Some(expected) => found.push(format!(
                "rotation.misreported-in-space: native {expected:?}, reported {reported:?}"
            )),
            _ => {}
        },
        // No space at all (no scale source, say) invents no rotation either.
        Ok(None) | Err(BackendError::UnsupportedOperation { .. }) => {}
        Err(error) => found.push(format!("rotation.space-failed: {error}")),
    }
    found
}

/// The work area an adapter reports for `output` is the native one, so it leaves the reserved
/// edge out, and the work-area source it declares is the one the platform has.
pub fn reserved_edge_violations(
    geometry: &dyn OutputGeometry,
    output: OutputId,
    native_work_area: Rect,
    native_source: WorkAreaSource,
) -> Vec<String> {
    let mut found = Vec::new();
    let declared = geometry.work_area_source();
    if declared != native_source {
        found.push(format!(
            "outputs.work-area-source: native {native_source:?}, declared {declared:?}"
        ));
    }
    match geometry.work_area(output) {
        Ok(area) if area == native_work_area => {}
        Ok(area) => found.push(format!(
            "outputs.reserved-edge: native {native_work_area:?}, reported {area:?}"
        )),
        Err(error) => found.push(format!("outputs.reserved-edge-unread: {error}")),
    }
    found
}

/// The identity of an output does not depend on the order it is listed in.
///
/// `before` and `after` list the same displays in a different order (or
/// with a different positional index): every handle keeps its [`OutputId`], and
/// the ids of one listing are unique. The name does not tell outputs apart: two equal monitors
/// share it.
pub fn output_identity_violations(
    before: &[tessera_backend::facets::OutputInfo],
    after: &[tessera_backend::facets::OutputInfo],
) -> Vec<String> {
    let mut found = Vec::new();
    for listing in [before, after] {
        let mut ids: Vec<OutputId> = listing.iter().map(|info| info.output).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() != listing.len() {
            found.push("outputs.identity-not-unique".to_owned());
        }
    }
    for info in before {
        let handle = OutputHandle::of(info);
        match after.iter().find(|other| OutputHandle::of(other) == handle) {
            Some(other) if other.output == info.output => {}
            Some(other) => found.push(format!(
                "outputs.identity-shifts-with-order: {}: {} then {}",
                handle.handle,
                info.output.raw(),
                other.output.raw()
            )),
            None => found.push(format!("outputs.name-lost: {}", handle.handle)),
        }
    }
    found
}

impl OutputEnumeration for FacetDriver {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        Ok(self.snapshot.outputs.clone())
    }
}

impl OutputGeometry for FacetDriver {
    fn scale(
        &self,
        _output: tessera_backend::OutputId,
    ) -> Result<tessera_core::geometry::RationalScale, tessera_backend::BackendError> {
        Err(tessera_backend::unsupported_operation(
            tessera_backend::BackendOperation::OutputGeometryRead,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }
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
        WorkAreaSource::TesseraComputedFromReservations
    }
    fn work_area(&self, _output: OutputId) -> Result<Rect, BackendError> {
        let _ = OutputEnumeration::outputs(self)?;
        Ok(self.snapshot.screen)
    }
}
