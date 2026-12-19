// SPDX-License-Identifier: GPL-3.0-or-later
//! The geometry rules decided before a request leaves for the peer, from the last snapshot.

use tessera_backend::WindowSizeLimits;
use tessera_backend::facets::WindowInfo;
use tessera_backend::operation::DiagnosticCode;
use tessera_core::geometry::Rect;

/// The frame to send for `target`, or why it is refused. A full-screen window is refused; a
/// window whose size is fixed is refused a new size; a new size is clamped to the client limits
/// plus the window's decoration. A window the snapshot did not carry is sent as asked.
pub(crate) fn preapply(
    target: Rect,
    window: Option<&WindowInfo>,
    limits: WindowSizeLimits,
) -> Result<Rect, DiagnosticCode> {
    let Some(window) = window else {
        return Ok(target);
    };
    if window.state.fullscreen.known() == Some(&true) {
        return Err(DiagnosticCode::WindowFullscreen);
    }
    let frame = window.frame;
    if (target.width(), target.height()) == (frame.width(), frame.height()) {
        return Ok(target);
    }
    if window.state.fixed_size.known() == Some(&true) {
        return Err(DiagnosticCode::WindowFixed);
    }
    let extra_width = frame.width().saturating_sub(window.client.width());
    let extra_height = frame.height().saturating_sub(window.client.height());
    let minimum = limits.minimum.map_or((0, 0), |min| (min.width, min.height));
    let maximum = limits.maximum.map_or((0, 0), |max| (max.width, max.height));
    // A maximum of 0 on an axis is no limit on that axis.
    let clamp = |value: u32, min: u32, max: u32, extra: u32| {
        let value = value.max(min.saturating_add(extra));
        if max == 0 {
            value
        } else {
            value.min(max.saturating_add(extra))
        }
    };
    Ok(Rect::new(
        target.x(),
        target.y(),
        clamp(target.width(), minimum.0, maximum.0, extra_width),
        clamp(target.height(), minimum.1, maximum.1, extra_height),
    )
    .unwrap_or(target))
}
