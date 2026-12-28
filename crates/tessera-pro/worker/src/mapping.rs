// SPDX-License-Identifier: Elastic-2.0
//! The mapping boundary: worker problems become typed errors, and validated
//! JSON assignments become typed placements.

use std::collections::BTreeMap;
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_core::layout::{Placement, WindowId};
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::{LayoutErrorCode, LayoutProblem, LayoutResponse};

use crate::CustomLayoutError;
use crate::geometry::{assignment_rect, screen_rect};

impl From<LayoutProblem> for CustomLayoutError {
    fn from(problem: LayoutProblem) -> Self {
        match problem.code {
            LayoutErrorCode::ProtocolVersion | LayoutErrorCode::Internal => {
                Self::WorkerFailed(problem.message)
            }
            LayoutErrorCode::InvalidRequest => Self::InvalidRequest(problem.message),
            LayoutErrorCode::JsException => Self::Js {
                message: problem.message,
            },
            LayoutErrorCode::InvalidGeometry => Self::InvalidGeometry {
                window: String::new(),
                detail: problem.message,
            },
            LayoutErrorCode::DeadlineExceeded => Self::DeadlineExceeded {
                deadline: Duration::ZERO,
            },
            LayoutErrorCode::UnsupportedOperation => Self::Unsupported(problem.message),
            LayoutErrorCode::SandboxUnavailable => Self::SandboxUnavailable(problem.message),
        }
    }
}

/// A successful worker answer. Only checked rectangles reach the event loop.
#[derive(Debug)]
pub struct ValidatedResponse {
    pub state: Option<serde_json::Value>,
    pub commands: Vec<String>,
    pub extends: Option<String>,
    pub main_window: Option<WindowId>,
    placements: Vec<Placement>,
}

impl ValidatedResponse {
    pub(crate) fn new(response: LayoutResponse, placements: Vec<Placement>) -> Self {
        let main_window = response.assignments.as_ref().and_then(|assignments| {
            placements
                .iter()
                .find(|placement| {
                    assignments
                        .get(&placement.window.raw().to_string())
                        .is_some_and(|frame| frame.is_main == Some(true))
                })
                .map(|placement| placement.window)
        });
        Self {
            state: response.state,
            commands: response.commands,
            extends: response.extends,
            main_window,
            placements,
        }
    }

    #[must_use]
    pub fn into_placements(self) -> Vec<Placement> {
        self.placements
    }
}

#[derive(Debug)]
pub(crate) struct ValidatedRects(BTreeMap<String, Rect>);

pub(crate) fn validate_response(
    request: &LayoutRequest,
    response: &LayoutResponse,
) -> Result<ValidatedRects, CustomLayoutError> {
    if let Some(problem) = &response.error {
        if problem.code == LayoutErrorCode::DeadlineExceeded {
            return Err(CustomLayoutError::DeadlineExceeded {
                deadline: Duration::from_millis(request.timeout_ms),
            });
        }
        return Err(problem.clone().into());
    }
    if response.protocol_version != PROTOCOL_VERSION {
        return Err(CustomLayoutError::ProtocolVersion {
            expected: PROTOCOL_VERSION,
            actual: response.protocol_version,
        });
    }
    let screen = screen_rect(&request.screen_frame).map_err(|error| {
        CustomLayoutError::InvalidRequest(format!("screen frame is invalid: {error}"))
    })?;
    let mut rects = BTreeMap::new();
    for (id, frame) in response.assignments.iter().flatten() {
        let rect = assignment_rect(request, id, frame, screen).map_err(|detail| {
            CustomLayoutError::InvalidGeometry {
                window: id.clone(),
                detail,
            }
        })?;
        rects.insert(id.clone(), rect);
    }
    Ok(ValidatedRects(rects))
}

/// Converts a successful response into typed placements in request order.
///
/// Window ids are decimal raw identifiers; the protocol keeps them opaque for
/// JavaScript. Missing assignment entries are omitted.
pub fn placements(
    request: &LayoutRequest,
    response: &LayoutResponse,
) -> Result<Vec<Placement>, CustomLayoutError> {
    ordered_placements(request, &validate_response(request, response)?)
}

pub(crate) fn ordered_placements(
    request: &LayoutRequest,
    rects: &ValidatedRects,
) -> Result<Vec<Placement>, CustomLayoutError> {
    let mut result = Vec::new();
    for window in &request.windows {
        let Some(&frame) = rects.0.get(window.id.as_str()) else {
            continue;
        };
        let raw = window.id.parse::<u64>().map_err(|_| {
            CustomLayoutError::InvalidRequest(format!(
                "window id `{}` is not a decimal window identifier",
                window.id
            ))
        })?;
        result.push(Placement {
            window: WindowId::new(raw),
            frame,
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use tessera_protocol::request::{Frame, JsWindow, LayoutOperation};
    use tessera_protocol::response::JsFrame;

    use super::*;

    fn request(screen: Frame) -> LayoutRequest {
        LayoutRequest {
            protocol_version: PROTOCOL_VERSION,
            operation: LayoutOperation::Evaluate,
            source: "function layout() {}".to_owned(),
            windows: vec![JsWindow::new("1", Frame::new(0.0, 0.0, 10.0, 10.0), false)],
            screen_frame: screen,
            state: None,
            extended_frames: None,
            timeout_ms: 500,
        }
    }

    fn response(assignments: &[(&str, f64)]) -> LayoutResponse {
        let assignments = assignments
            .iter()
            .map(|&(id, width)| {
                let frame = JsFrame {
                    x: 0.0,
                    y: 0.0,
                    width,
                    height: 100.0,
                    is_main: None,
                    unconstrained_dimension: None,
                };
                (id.to_owned(), frame)
            })
            .collect::<BTreeMap<_, _>>();
        LayoutResponse {
            protocol_version: PROTOCOL_VERSION,
            assignments: Some(assignments),
            state: None,
            commands: Vec::new(),
            extends: None,
            error: None,
        }
    }

    const SCREEN: Frame = Frame::new(0.0, 0.0, 200.0, 100.0);

    #[test]
    fn a_valid_response_passes_validation() {
        validate_response(&request(SCREEN), &response(&[("1", 50.0)])).expect("valid response");
    }

    #[test]
    fn an_invalid_screen_is_an_invalid_request() {
        let bad = Frame::new(0.0, 0.0, 0.0, 100.0);
        let error = validate_response(&request(bad), &response(&[])).expect_err("screen");
        assert!(
            matches!(error, CustomLayoutError::InvalidRequest(_)),
            "{error:?}"
        );
    }

    #[test]
    fn an_assignment_for_an_unknown_window_is_invalid_geometry() {
        let error = validate_response(&request(SCREEN), &response(&[("2", 50.0)]))
            .expect_err("unknown window");
        assert!(
            matches!(&error, CustomLayoutError::InvalidGeometry { window, detail }
                if window == "2" && detail.contains("unknown window")),
            "{error:?}"
        );
    }

    #[test]
    fn a_frame_outside_the_screen_is_invalid_geometry() {
        let error = validate_response(&request(SCREEN), &response(&[("1", 500.0)]))
            .expect_err("frame outside screen");
        assert!(
            matches!(&error, CustomLayoutError::InvalidGeometry { window, .. } if window == "1"),
            "{error:?}"
        );
    }

    #[test]
    fn placements_reports_the_frame_error_of_the_assigned_window() {
        let error = placements(&request(SCREEN), &response(&[("1", 500.0)]))
            .expect_err("frame outside screen");
        assert!(
            matches!(&error, CustomLayoutError::InvalidGeometry { window, .. } if window == "1"),
            "{error:?}"
        );
    }

    #[test]
    fn placements_converts_frames_against_an_offset_screen() {
        let screen = Frame::new(100.0, 50.0, 200.0, 100.0);
        let mut response = response(&[("1", 40.0)]);
        let frame = response
            .assignments
            .as_mut()
            .and_then(|assignments| assignments.get_mut("1"))
            .expect("frame");
        frame.x = 250.0;
        frame.y = 60.0;
        frame.height = 40.0;
        let placed = placements(&request(screen), &response).expect("placements");
        assert_eq!(
            placed,
            vec![Placement {
                window: WindowId::new(1),
                frame: Rect::new(250, 60, 40, 40).expect("rect"),
            }]
        );
    }

    #[test]
    fn placements_rejects_an_assignment_for_an_unknown_window() {
        let error =
            placements(&request(SCREEN), &response(&[("2", 50.0)])).expect_err("unknown window");
        assert!(
            matches!(&error, CustomLayoutError::InvalidGeometry { window, detail }
                if window == "2" && detail.contains("unknown window")),
            "{error:?}"
        );
    }

    #[test]
    fn validate_response_preserves_request_deadline_on_timeout() {
        let mut req = request(SCREEN);
        req.timeout_ms = 250;
        let resp = LayoutResponse::failure(
            PROTOCOL_VERSION,
            LayoutErrorCode::DeadlineExceeded,
            "JavaScript exceeded its deadline",
        );
        let error = validate_response(&req, &resp).expect_err("deadline exceeded");
        assert!(
            matches!(error, CustomLayoutError::DeadlineExceeded { deadline } if deadline == Duration::from_millis(250)),
            "{error:?}"
        );
    }
}
