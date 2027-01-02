// SPDX-License-Identifier: GPL-3.0-or-later
//! Dev-only fake and contract checks for [`tessera_ui::preferences::offscreen`].
//!
//! A fake result is contract evidence only; it never counts as real-page paint
//! evidence for any UI provider.

use tessera_ui::preferences::offscreen::{
    OffscreenCaptureError, OffscreenCaptureRequest, OffscreenCaptureResult,
    OffscreenPreferencesCapture, UnsupportedOffscreenCapture, validate_request, validate_result,
};

/// Programmable fake returning independently supplied observations or an error.
pub struct FakeOffscreenCapture {
    outcome: Result<OffscreenCaptureResult, OffscreenCaptureError>,
}

impl FakeOffscreenCapture {
    /// Builds a fake that returns `result` verbatim after request validation.
    #[must_use]
    pub fn returning(result: OffscreenCaptureResult) -> Self {
        Self {
            outcome: Ok(result),
        }
    }

    /// Builds a fake that returns `error` after request validation.
    #[must_use]
    pub fn failing(error: OffscreenCaptureError) -> Self {
        Self {
            outcome: Err(error),
        }
    }
}

impl OffscreenPreferencesCapture for FakeOffscreenCapture {
    fn capture(
        &self,
        request: OffscreenCaptureRequest,
    ) -> Result<OffscreenCaptureResult, OffscreenCaptureError> {
        validate_request(&request)?;
        self.outcome.clone()
    }
}

/// Asserts that `capture` refuses `request` with `expected`.
pub fn assert_capture_refuses(
    capture: &dyn OffscreenPreferencesCapture,
    request: OffscreenCaptureRequest,
    expected: &OffscreenCaptureError,
) {
    let actual = capture
        .capture(request)
        .expect_err("invalid or unsupported capture must fail");
    crate::assert_eq!(&actual, expected);
}

/// Asserts that `UnsupportedOffscreenCapture` returns `UnsupportedCapability`.
pub fn assert_unsupported_capture(request: OffscreenCaptureRequest) {
    assert_capture_refuses(
        &UnsupportedOffscreenCapture,
        request,
        &OffscreenCaptureError::UnsupportedCapability,
    );
}

/// Validates a captured result against the requested viewport and scale.
///
/// # Errors
///
/// Returns [`OffscreenCaptureError`] when the result violates dimensions,
/// byte length, unique node ids, or icon bounds.
pub fn check_capture_result(
    request: &OffscreenCaptureRequest,
    result: &OffscreenCaptureResult,
) -> Result<(), OffscreenCaptureError> {
    validate_result(request.viewport, request.scale, result)
}

#[cfg(test)]
mod tests;
