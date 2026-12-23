// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use std::collections::*;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tessera_backend::*;
use tessera_core::geometry::*;

struct EnumOnlyDriver {
    outputs: Vec<OutputInfo>,
}

impl OutputEnumeration for EnumOnlyDriver {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        Ok(self.outputs.clone())
    }
}

struct GeometryOnlyDriver {
    area: Rect,
    scale: RationalScale,
    rotation: Rotation,
}

impl OutputGeometry for GeometryOnlyDriver {
    fn work_area_source(&self) -> WorkAreaSource {
        WorkAreaSource::TesseraComputedFromReservations
    }
    fn work_area(&self, _output: OutputId) -> Result<Rect, BackendError> {
        Ok(self.area)
    }

    fn scale(&self, _output: OutputId) -> Result<RationalScale, BackendError> {
        Ok(self.scale)
    }

    fn rotation(&self, _output: OutputId) -> Result<Rotation, BackendError> {
        Ok(self.rotation)
    }
}

struct DefaultGeometryDriver {
    area: Rect,
}

impl OutputGeometry for DefaultGeometryDriver {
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
        Ok(self.area)
    }
}

#[test]
fn output_enumeration_finds_by_stable_id() {
    let id1 = OutputId::from_stable_key("eDP-1");
    let id2 = OutputId::from_stable_key("HDMI-1");
    let driver = EnumOnlyDriver {
        outputs: vec![
            OutputInfo {
                identity: None,
                physical_size: tessera_core::PhysicalSize::Unknown(
                    tessera_core::PhysicalUnknown::Unsupported,
                ),
                output: id1,
                name: "eDP-1".to_string(),
                frame: Some(Rect::new(0, 0, 1920, 1080).unwrap()),
                primary: true,
                connected: true,
                connector: None,
            },
            OutputInfo {
                identity: None,
                physical_size: tessera_core::PhysicalSize::Unknown(
                    tessera_core::PhysicalUnknown::Unsupported,
                ),
                output: id2,
                name: "HDMI-1".to_string(),
                frame: Some(Rect::new(1920, 0, 2560, 1440).unwrap()),
                primary: false,
                connected: true,
                connector: None,
            },
        ],
    };

    let found = driver.output_by_id(id1).unwrap().unwrap();
    assert_eq!(found.name, "eDP-1");
    assert!(found.primary);

    let found2 = driver.output_by_id(id2).unwrap().unwrap();
    assert_eq!(found2.name, "HDMI-1");
    assert!(!found2.primary);

    let unknown = OutputId::from_stable_key("DP-3");
    assert!(driver.output_by_id(unknown).unwrap().is_none());
}

#[test]
fn output_geometry_defaults_and_coordinate_space() {
    let area = Rect::new(0, 0, 1920, 1080).unwrap();
    let default_driver = DefaultGeometryDriver { area };
    let id = OutputId::from_stable_key("eDP-1");

    assert_eq!(default_driver.work_area(id).unwrap(), area);
    assert!(matches!(
        default_driver.scale(id),
        Err(BackendError::UnsupportedOperation { .. })
    ));
    assert!(matches!(
        default_driver.rotation(id),
        Err(BackendError::UnsupportedOperation { .. })
    ));
    assert_eq!(
        default_driver.work_area_source(),
        WorkAreaSource::TesseraComputedFromReservations
    );

    assert!(matches!(
        default_driver.coordinate_space(id),
        Err(BackendError::UnsupportedOperation { .. })
    ));
}

#[test]
fn output_geometry_custom_scale_and_rotation() {
    let area = Rect::new(1920, 0, 3840, 2160).unwrap();
    let scale = RationalScale::new(3, 2).unwrap(); // 1.5x scale
    let rotation = Rotation::Rotate90;
    let driver = GeometryOnlyDriver {
        area,
        scale,
        rotation,
    };
    let id = OutputId::from_stable_key("DP-1");

    assert_eq!(driver.work_area(id).unwrap(), area);
    assert_eq!(driver.scale(id).unwrap(), scale);
    assert_eq!(driver.rotation(id).unwrap(), rotation);

    let cs = driver.coordinate_space(id).unwrap().unwrap();
    assert_eq!(cs.scale(), scale);
    assert_eq!(cs.rotation(), Some(rotation));
    assert_eq!(cs.bounds(), Some(area));
}

struct UnknownRotationDriver {
    area: Rect,
    scale: RationalScale,
}

impl OutputGeometry for UnknownRotationDriver {
    fn work_area_source(&self) -> WorkAreaSource {
        WorkAreaSource::TesseraComputedFromReservations
    }
    fn work_area(&self, _output: OutputId) -> Result<Rect, BackendError> {
        Ok(self.area)
    }

    fn scale(&self, _output: OutputId) -> Result<RationalScale, BackendError> {
        Ok(self.scale)
    }

    fn rotation(&self, _output: OutputId) -> Result<Rotation, BackendError> {
        Err(tessera_backend::unsupported_operation(
            tessera_backend::BackendOperation::OutputGeometryRead,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }
}

#[test]
fn unsupported_rotation_keeps_the_reported_scale_and_stays_unknown() {
    let area = Rect::new(0, 0, 2880, 1800).unwrap();
    let scale = RationalScale::new(3, 2).unwrap();
    let driver = UnknownRotationDriver { area, scale };
    let id = OutputId::from_stable_key("eDP-1");

    let cs = driver.coordinate_space(id).unwrap().unwrap();

    assert_eq!(
        cs.scale(),
        scale,
        "a valid scale must survive an unknown rotation"
    );
    assert_eq!(
        cs.rotation(),
        None,
        "an unknown rotation is never reported as Normal"
    );
    assert_eq!(cs.bounds(), Some(area));
}
