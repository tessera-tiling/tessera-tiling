// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in offscreen Preferences capture contract for test and preview callers.
//!
//! This contract carries only the minimal observations needed to inspect a
//! completed real paint: node identity, logical frame, optional role, selected
//! state, and any icon source paired with its final painted logical bounds. It
//! intentionally omits control text, drafts, backing values, and raw node state.

use crate::preferences::WindowSession;
use crate::preferences::navigation::SectionId;
use crate::thumbnail::Thumbnail;
use crate::toolkit::component::Role;
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Rect, Viewport};
use crate::toolkit::paint::RectF;

/// A request to open `sequence` on one private Preferences host and capture one
/// completed frame at `viewport` and `scale`.
pub struct OffscreenCaptureRequest {
    pub session: WindowSession,
    pub sequence: Vec<SectionId>,
    pub viewport: Viewport,
    pub dark: bool,
    pub scale: u32,
}

impl std::fmt::Debug for OffscreenCaptureRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OffscreenCaptureRequest")
            .field("sequence", &self.sequence)
            .field("viewport", &self.viewport)
            .field("dark", &self.dark)
            .field("scale", &self.scale)
            .finish_non_exhaustive()
    }
}

/// The icon source observed at the final painter layout for one node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedIconSource {
    Glyph(&'static str),
    Svg(&'static [u8]),
}

/// An observed icon source paired with its final painted bounds in logical page
/// coordinates whose top-left origin is `(0.0, 0.0)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObservedIcon {
    pub source: ObservedIconSource,
    pub bounds: RectF,
}

/// Minimal observation of one node from the completed paint scene.
#[derive(Clone, Debug, PartialEq)]
pub struct CapturedNode {
    pub id: NodeId,
    pub frame: Rect,
    pub role: Option<Role>,
    pub selected: Option<bool>,
    pub icon: Option<ObservedIcon>,
}

/// Completed offscreen image and same-scene readback.
#[derive(Clone, Debug, PartialEq)]
pub struct OffscreenCaptureResult {
    pub image: Thumbnail,
    pub nodes: Vec<CapturedNode>,
}

/// Typed reasons an offscreen capture request cannot succeed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OffscreenCaptureError {
    #[error("offscreen capture capability is unsupported")]
    UnsupportedCapability,
    #[error("offscreen capture renderer is unsupported")]
    UnsupportedRenderer,
    #[error("offscreen capture readback is unsupported")]
    UnsupportedReadback,
    #[error("offscreen capture sequence is empty")]
    EmptySequence,
    #[error("offscreen capture section is not registered: {slug}")]
    UnregisteredSection { slug: &'static str },
    #[error("offscreen capture section is not offered: {slug}")]
    UnavailableSection { slug: &'static str },
    #[error("offscreen capture viewport is invalid: {width}x{height}")]
    InvalidViewport { width: u32, height: u32 },
    #[error("offscreen capture scale is unsupported: {scale}")]
    InvalidScale { scale: u32 },
    #[error("offscreen capture dimensions overflow")]
    DimensionOverflow,
    #[error("offscreen capture image buffer length mismatch: expected {expected}, got {actual}")]
    ImageLengthMismatch { expected: usize, actual: usize },
    #[error("offscreen capture returned duplicate node id")]
    DuplicateNodeId,
    #[error("offscreen capture returned invalid icon bounds")]
    InvalidIconBounds,
    #[error("offscreen capture rendering failed: {reason}")]
    RenderFailed { reason: &'static str },
    #[error("offscreen capture readback failed: {reason}")]
    ReadbackFailed { reason: &'static str },
    #[error("offscreen capture rejected unexpected external service: {service}")]
    UnexpectedExternalService { service: &'static str },
}

/// A single opt-in offscreen Preferences capture operation.
pub trait OffscreenPreferencesCapture {
    /// Opens the requested section sequence and returns the completed image and
    /// same-scene readback.
    ///
    /// # Errors
    ///
    /// Returns [`OffscreenCaptureError`] when capture is unsupported, the
    /// request is invalid, rendering or readback fails, or the result violates
    /// the contract invariants.
    fn capture(
        &self,
        request: OffscreenCaptureRequest,
    ) -> Result<OffscreenCaptureResult, OffscreenCaptureError>;
}

/// Explicit unsupported implementation for providers without offscreen capture.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnsupportedOffscreenCapture;

impl OffscreenPreferencesCapture for UnsupportedOffscreenCapture {
    fn capture(
        &self,
        _request: OffscreenCaptureRequest,
    ) -> Result<OffscreenCaptureResult, OffscreenCaptureError> {
        Err(OffscreenCaptureError::UnsupportedCapability)
    }
}

/// Computes `(physical_width, physical_height, rgba_len)` with checked math.
///
/// # Errors
///
/// Returns [`OffscreenCaptureError`] for zero dimensions, unsupported scale, or
/// arithmetic overflow.
pub fn validate_dimensions(
    viewport: Viewport,
    scale: u32,
) -> Result<(usize, usize, usize), OffscreenCaptureError> {
    let width = viewport.size.width;
    let height = viewport.size.height;
    if width == 0 || height == 0 {
        return Err(OffscreenCaptureError::InvalidViewport { width, height });
    }
    if !matches!(scale, 1 | 2) {
        return Err(OffscreenCaptureError::InvalidScale { scale });
    }
    let phys_w = width
        .checked_mul(scale)
        .ok_or(OffscreenCaptureError::DimensionOverflow)?;
    let phys_h = height
        .checked_mul(scale)
        .ok_or(OffscreenCaptureError::DimensionOverflow)?;
    let phys_w = usize::try_from(phys_w).map_err(|_| OffscreenCaptureError::DimensionOverflow)?;
    let phys_h = usize::try_from(phys_h).map_err(|_| OffscreenCaptureError::DimensionOverflow)?;
    let len = phys_w
        .checked_mul(phys_h)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(OffscreenCaptureError::DimensionOverflow)?;
    Ok((phys_w, phys_h, len))
}

/// Validates `request` before constructing a host or renderer.
///
/// # Errors
///
/// Returns [`OffscreenCaptureError`] when the sequence is empty, contains an
/// unregistered or unavailable section, or the dimensions/scale overflow.
pub fn validate_request(
    request: &OffscreenCaptureRequest,
) -> Result<(usize, usize, usize), OffscreenCaptureError> {
    let dims = validate_dimensions(request.viewport, request.scale)?;
    if request.sequence.is_empty() {
        return Err(OffscreenCaptureError::EmptySequence);
    }
    let registered = SectionId::all();
    let model = (request.session.snapshot_provider)();
    for &section in &request.sequence {
        if !registered.contains(&section) {
            return Err(OffscreenCaptureError::UnregisteredSection { slug: section.id() });
        }
        if !section.offered(&model) {
            return Err(OffscreenCaptureError::UnavailableSection { slug: section.id() });
        }
    }
    Ok(dims)
}

/// Validates `result` against `viewport` and `scale` before returning it.
///
/// # Errors
///
/// Returns [`OffscreenCaptureError`] on mismatched dimensions/byte length,
/// duplicate node ids, or icon bounds that are non-finite, non-positive, or
/// outside the logical viewport.
pub fn validate_result(
    viewport: Viewport,
    scale: u32,
    result: &OffscreenCaptureResult,
) -> Result<(), OffscreenCaptureError> {
    let (expected_w, expected_h, expected_len) = validate_dimensions(viewport, scale)?;
    if result.image.width != expected_w || result.image.height != expected_h {
        return Err(OffscreenCaptureError::ImageLengthMismatch {
            expected: expected_len,
            actual: result.image.rgba.len(),
        });
    }
    if result.image.rgba.len() != expected_len {
        return Err(OffscreenCaptureError::ImageLengthMismatch {
            expected: expected_len,
            actual: result.image.rgba.len(),
        });
    }
    let view_w = f64::from(viewport.size.width);
    let view_h = f64::from(viewport.size.height);
    let mut seen = std::collections::BTreeSet::new();
    for node in &result.nodes {
        if !seen.insert(&node.id) {
            return Err(OffscreenCaptureError::DuplicateNodeId);
        }
        if let Some(icon) = node.icon {
            let b = icon.bounds;
            let valid = b.x.is_finite()
                && b.y.is_finite()
                && b.width.is_finite()
                && b.height.is_finite()
                && b.width > 0.0
                && b.height > 0.0
                && b.x >= 0.0
                && b.y >= 0.0
                && b.x + b.width <= view_w
                && b.y + b.height <= view_h;
            if !valid {
                return Err(OffscreenCaptureError::InvalidIconBounds);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
