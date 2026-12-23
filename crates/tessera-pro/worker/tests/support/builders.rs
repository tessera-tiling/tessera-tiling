// SPDX-License-Identifier: Elastic-2.0
use tessera_protocol::request::{Frame, JsWindow};

pub fn window(id: &str, frame: Frame) -> JsWindow {
    JsWindow::new(id, frame, false)
}

pub fn window_at(id: &str, x: f64, y: f64, width: f64, height: f64) -> JsWindow {
    window(id, Frame::new(x, y, width, height))
}

/// A 100x100 window at the origin.
pub fn window_100x100(id: &str) -> JsWindow {
    window_at(id, 0.0, 0.0, 100.0, 100.0)
}

/// A screen whose origin is `(0, 0)`.
pub fn screen_of(width: f64, height: f64) -> Frame {
    Frame::new(0.0, 0.0, width, height)
}
