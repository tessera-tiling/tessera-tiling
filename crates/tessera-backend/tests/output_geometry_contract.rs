// SPDX-License-Identifier: GPL-3.0-or-later
//! Output geometry normalization contract: the boundary clips a work area to
//! its output frame, rejects one that shares no area with it, keeps an unread
//! scale unavailable instead of 1×, passes exact fractions through and stamps
//! provenance.

use rstest::rstest;
use tessera_backend::facets::normalize::{
    OutputGeometryRejection, OutputProvenance, normalize_output_geometry, validate_output_geometry,
};
use tessera_backend::facets::{OutputGeometry, WorkAreaSource};
use tessera_backend::{BackendError, OutputId, OutputInfo};
use tessera_backend_test_support::assert_eq;
use tessera_core::geometry::{RationalScale, Rect, Rotation};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("non-empty rect")
}

fn output(frame: Option<Rect>) -> OutputInfo {
    OutputInfo {
        identity: None,
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        output: OutputId::new(1),
        name: "Test".to_string(),
        connector: None,
        frame,
        primary: false,
        connected: true,
    }
}

#[rstest]
#[case::reserved_edges_kept_byte_exact(
    Some(rect(0, 0, 1920, 1080)),
    rect(0, 32, 1920, 1016),
    Ok(rect(0, 32, 1920, 1016))
)]
#[case::no_frame(None, rect(0, 0, 1920, 1080), Ok(rect(0, 0, 1920, 1080)))]
#[case::disjoint(
    Some(rect(0, 0, 1920, 1080)),
    rect(2000, 0, 500, 500),
    Err(OutputGeometryRejection::NoIntersectionWithFrame)
)]
#[case::edge_contact_only(
    Some(rect(0, 0, 1920, 1080)),
    rect(1920, 0, 500, 500),
    Err(OutputGeometryRejection::NoIntersectionWithFrame)
)]
#[case::partial_overflow_clipped(
    Some(rect(0, 0, 1920, 1080)),
    rect(0, 0, 2000, 1080),
    Ok(rect(0, 0, 1920, 1080))
)]
#[case::negative_origin_clipped(Some(rect(0, 0, 1920, 1080)), rect(-100, 0, 1920, 1080), Ok(rect(0, 0, 1820, 1080)))]
#[case::left_monitor_negative_origin(Some(rect(-1920, 0, 1920, 1080)), rect(-1920, 40, 1920, 1040), Ok(rect(-1920, 40, 1920, 1040)))]
#[case::edge_overflowing_i32_clipped(
    Some(rect(0, 0, 1920, 1080)),
    rect(1000, 0, 2_147_483_647, 1080),
    Ok(rect(1000, 0, 920, 1080))
)]
fn validates_work_area_against_frame(
    #[case] frame: Option<Rect>,
    #[case] work: Rect,
    #[case] expected: Result<Rect, OutputGeometryRejection>,
) {
    assert_eq!(validate_output_geometry(&output(frame), work), expected);
}

#[test]
fn empty_bounds_cannot_be_constructed() {
    assert_eq!(Rect::new(0, 0, 0, 1080), None);
    assert_eq!(Rect::new(0, 0, 1920, 0), None);
}

#[test]
fn keeps_missing_scale_unavailable_instead_of_one() {
    let frame = rect(0, 0, 1920, 1080);
    let out = output(Some(frame));
    let unknown =
        normalize_output_geometry(&out, frame, None, None, OutputProvenance::Fresh).unwrap();
    let read_one = normalize_output_geometry(
        &out,
        frame,
        Some(RationalScale::ONE),
        None,
        OutputProvenance::Fresh,
    )
    .unwrap();

    assert_eq!(unknown.scale(), None);
    assert_eq!(read_one.scale(), Some(RationalScale::ONE));
    assert_eq!(unknown.rotation(), None);
}

#[rstest]
#[case::three_halves(3, 2)]
#[case::five_quarters(5, 4)]
#[case::double(2, 1)]
fn passes_exact_fractional_scales_through(#[case] numerator: u32, #[case] denominator: u32) {
    let frame = rect(0, 0, 1920, 1080);
    let scale = RationalScale::new(numerator, denominator).unwrap();
    let normalized = normalize_output_geometry(
        &output(Some(frame)),
        frame,
        Some(scale),
        None,
        OutputProvenance::Fresh,
    )
    .unwrap();
    assert_eq!(normalized.scale(), Some(scale));
}

#[rstest]
#[case::fresh(OutputProvenance::Fresh)]
#[case::stale(OutputProvenance::Stale)]
fn stamps_provenance(#[case] provenance: OutputProvenance) {
    let normalized = normalize_output_geometry(
        &output(Some(rect(0, 0, 1920, 1080))),
        rect(0, 32, 1920, 1016),
        None,
        None,
        provenance,
    )
    .unwrap();
    assert_eq!(normalized.provenance(), provenance);
    assert_eq!(normalized.output(), OutputId::new(1));
}

#[test]
fn normalize_rejects_invalid_geometry() {
    assert_eq!(
        normalize_output_geometry(
            &output(Some(rect(0, 0, 1920, 1080))),
            rect(2000, 0, 500, 500),
            None,
            None,
            OutputProvenance::Fresh,
        ),
        Err(OutputGeometryRejection::NoIntersectionWithFrame)
    );
}

/// An adapter's native reads, already converted to the declared space.
struct NativeReads {
    work_area: Rect,
    scale: Option<RationalScale>,
}

impl OutputGeometry for NativeReads {
    fn work_area(&self, _output: OutputId) -> Result<Rect, BackendError> {
        Ok(self.work_area)
    }
    fn work_area_source(&self) -> WorkAreaSource {
        WorkAreaSource::PlatformEnforcedReservation
    }
    fn scale(&self, output: OutputId) -> Result<RationalScale, BackendError> {
        self.scale
            .ok_or_else(|| BackendError::malformed("scale", format!("{output:?}")))
    }
    fn rotation(&self, _output: OutputId) -> Result<Rotation, BackendError> {
        Ok(Rotation::Normal)
    }
}

#[test]
fn an_adapter_read_reaches_layout_clipped_fresh_and_with_its_exact_scale() {
    let reads = NativeReads {
        work_area: rect(-100, 32, 2020, 1048),
        scale: RationalScale::new(5, 4),
    };
    let normalized = reads
        .normalized_geometry(&output(Some(rect(0, 0, 1920, 1080))))
        .unwrap();
    assert_eq!(normalized.work_area(), rect(0, 32, 1920, 1048));
    assert_eq!(normalized.scale(), RationalScale::new(5, 4));
    assert_eq!(normalized.rotation(), Some(Rotation::Normal));
    assert_eq!(normalized.provenance(), OutputProvenance::Fresh);
}

#[test]
fn an_adapter_without_a_scale_read_reaches_layout_unavailable_not_one() {
    let frame = rect(0, 0, 1920, 1080);
    let reads = NativeReads {
        work_area: frame,
        scale: None,
    };
    let normalized = reads.normalized_geometry(&output(Some(frame))).unwrap();
    assert_eq!(normalized.scale(), None);
}

#[test]
fn an_adapter_work_area_outside_its_output_is_a_malformed_read() {
    let reads = NativeReads {
        work_area: rect(2000, 0, 500, 500),
        scale: Some(RationalScale::ONE),
    };
    let error = reads
        .normalized_geometry(&output(Some(rect(0, 0, 1920, 1080))))
        .unwrap_err();
    assert!(matches!(error, BackendError::Malformed { .. }), "{error:?}");
}
