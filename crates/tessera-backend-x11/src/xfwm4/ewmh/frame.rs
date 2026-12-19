// SPDX-License-Identifier: GPL-3.0-or-later
//! The frame of a client: its geometry and the extents around it.

use super::*;
/// X11 frame extents translated to the protocol-neutral core geometry policy.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FrameShape {
    pub decorations: FrameExtents,
    pub client_side: Option<FrameExtents>,
}

impl FrameShape {
    fn policy(self) -> tessera_core::geometry_policy::FrameShape {
        use tessera_core::geometry::Insets;
        let insets = |extents: FrameExtents| Insets {
            top: extents.top,
            right: extents.right,
            bottom: extents.bottom,
            left: extents.left,
        };
        tessera_core::geometry_policy::FrameShape {
            decorations: insets(self.decorations),
            client_side: self.client_side.map(insets),
        }
    }

    pub fn frame_of(self, client: Rect) -> Option<Rect> {
        self.policy().frame_of(client)
    }

    pub fn client_of(self, frame: Rect) -> Option<Rect> {
        self.policy().client_of(frame)
    }

    pub fn request(self, target: Rect) -> Option<(i32, i32, u32, u32)> {
        self.policy().request(target)
    }
}

/// The frame of a client: its position and size, expanded by the extents of
/// the window manager frame.
///
/// A client the server cannot measure anymore has no frame, so it is dropped
/// instead of reported with a bogus geometry.
pub fn client_frame(
    source: &(impl PropertySource + ?Sized),
    frames: &impl FrameSource,
    root: Window,
    client: Window,
    atoms: &Atoms,
) -> Result<Option<Rect>, BackendError> {
    Ok(client_frame_shape(source, frames, root, client, atoms)?.map(|(frame, _)| frame))
}

/// [`client_frame`] with the shape it was computed from, so a caller that also needs the
/// client-side extents reads them once.
pub fn client_frame_shape(
    source: &(impl PropertySource + ?Sized),
    frames: &impl FrameSource,
    root: Window,
    client: Window,
    atoms: &Atoms,
) -> Result<Option<(Rect, FrameShape)>, BackendError> {
    let Some((width, height)) = frames.geometry(client)? else {
        return Ok(None);
    };
    let Some((x, y)) = frames.translate(client, root)? else {
        return Ok(None);
    };
    let client_rect = Rect::new(
        i32::from(x),
        i32::from(y),
        u32::from(width),
        u32::from(height),
    );
    let shape = read_frame_shape(source, client, atoms)?;
    Ok(client_rect
        .and_then(|rect| shape.frame_of(rect))
        .map(|frame| (frame, shape)))
}

/// Reads both extents that shape one client's tiled frame.
///
/// A geometry request needs a number, so unknown decorations count as zero
/// here; use [`read_frame_shape_reporting`] when the caller also reports them.
pub fn read_frame_shape(
    source: &(impl PropertySource + ?Sized),
    window: Window,
    atoms: &Atoms,
) -> Result<FrameShape, BackendError> {
    read_frame_shape_reporting(source, window, atoms).map(|(shape, _)| shape)
}

/// [`read_frame_shape`] plus the `_NET_FRAME_EXTENTS` as read, `None` when the
/// property is absent (the shape then carries zero decorations).
pub fn read_frame_shape_reporting(
    source: &(impl PropertySource + ?Sized),
    window: Window,
    atoms: &Atoms,
) -> Result<(FrameShape, Option<FrameExtents>), BackendError> {
    let reported = read_frame_extents(source, window, atoms)?;
    let decorations = reported.unwrap_or_default();
    let client_side = source
        .property(window, atoms.gtk_frame_extents)?
        .and_then(|property| gtk_frame_extents(property.type_, property.format, &property.bytes));
    Ok((
        FrameShape {
            decorations,
            client_side,
        },
        reported,
    ))
}
