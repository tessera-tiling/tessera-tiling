// SPDX-License-Identifier: Elastic-2.0
//! Decodes the frames of the JavaScript layout path. The rounding, tolerance and containment
//! rules live in `tessera_core::geometry`; this module only reads the protocol types.

use tessera_core::geometry::{FractionalFrame, FrameError, Rect, screen_frame_to_rect};
use tessera_protocol::request::{Frame, LayoutRequest};
use tessera_protocol::response::JsFrame;

struct CoreFrame(FractionalFrame);

impl From<&Frame> for CoreFrame {
    fn from(frame: &Frame) -> Self {
        Self(FractionalFrame::new(
            frame.x,
            frame.y,
            frame.width,
            frame.height,
        ))
    }
}

impl From<&JsFrame> for CoreFrame {
    fn from(frame: &JsFrame) -> Self {
        Self(FractionalFrame::new(
            frame.x,
            frame.y,
            frame.width,
            frame.height,
        ))
    }
}

/// Converts the screen frame into a core rectangle.
pub fn screen_rect(frame: &Frame) -> Result<Rect, FrameError> {
    screen_frame_to_rect(&CoreFrame::from(frame).0)
}

/// Converts a JavaScript frame into a core rectangle fully contained in `screen`.
pub(crate) fn frame_to_rect(frame: &JsFrame, screen: Rect) -> Result<Rect, FrameError> {
    tessera_core::geometry::frame_to_rect(&CoreFrame::from(frame).0, screen)
}

/// Apply the same window and geometry rules to script output and untrusted wire data.
pub(crate) fn assignment_rect(
    request: &LayoutRequest,
    id: &str,
    frame: &JsFrame,
    screen: Rect,
) -> Result<Rect, String> {
    if !request.windows.iter().any(|window| window.id == id) {
        return Err(format!("assignment for unknown window `{id}`"));
    }
    frame_to_rect(frame, screen)
        .map_err(|error| format!("assignment for `{id}` is invalid: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_js_fields_into_the_core_rule() {
        let screen = screen_rect(&Frame::new(0.0, 0.0, 1000.0, 800.0)).expect("screen");
        let frame = JsFrame {
            x: 0.6,
            y: 0.4,
            width: 499.5,
            height: 799.5,
            is_main: None,
            unconstrained_dimension: None,
        };
        assert_eq!(
            frame_to_rect(&frame, screen),
            Ok(Rect::new(1, 0, 499, 800).expect("rect"))
        );
    }
}
