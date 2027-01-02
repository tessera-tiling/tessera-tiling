// SPDX-License-Identifier: GPL-3.0-or-later
//! A server-side background that includes the first paint of the client.

use tessera_backend::{BackendError, BackendOperation};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt, CreateGCAux, GcontextWrapper, ImageFormat,
    ImageOrder, PixmapWrapper, VisualClass, Window,
};
use x11rb::rust_connection::RustConnection;

use crate::error::protocol_error;

/// The window retains the pixmap after the local handles are released.
pub fn install_background_image(
    connection: &RustConnection,
    window: Window,
    width: u16,
    height: u16,
    pixels: &[u8],
) -> Result<bool, BackendError> {
    let stride = usize::from(width) * 4;
    let setup = connection.setup();
    if width == 0
        || height == 0
        || stride.checked_mul(usize::from(height)) != Some(pixels.len())
        || setup.image_byte_order != ImageOrder::LSB_FIRST
    {
        return Ok(false);
    }
    let op = BackendOperation::WindowInspect;
    let visual = connection
        .get_window_attributes(window)
        .map_err(protocol_error(op))?
        .reply()
        .map_err(protocol_error(op))?
        .visual;
    let Some(depth) = setup
        .roots
        .iter()
        .flat_map(|s| &s.allowed_depths)
        .find(|d| {
            matches!(d.depth, 24 | 32)
                && d.visuals.iter().any(|v| {
                    v.visual_id == visual
                        && v.class == VisualClass::TRUE_COLOR
                        && [v.red_mask, v.green_mask, v.blue_mask] == [0xff0000, 0xff00, 0xff]
                })
        })
        .map(|d| d.depth)
    else {
        return Ok(false);
    };
    if !setup
        .pixmap_formats
        .iter()
        .any(|f| f.depth == depth && f.bits_per_pixel == 32)
    {
        return Ok(false);
    }
    let op = BackendOperation::WindowObserve;
    let (pixmap, created) =
        PixmapWrapper::create_pixmap_and_get_cookie(connection, depth, window, width, height)
            .map_err(protocol_error(op))?;
    created.check().map_err(protocol_error(op))?;
    let (gc, created) =
        GcontextWrapper::create_gc_and_get_cookie(connection, pixmap.pixmap(), &CreateGCAux::new())
            .map_err(protocol_error(op))?;
    created.check().map_err(protocol_error(op))?;
    // PutImage has a 24-byte header. Stay within the ordinary request limit even at HiDPI.
    let rows = (usize::from(setup.maximum_request_length) * 4).saturating_sub(24) / stride;
    if rows == 0 || height > i16::MAX as u16 {
        return Ok(false);
    }
    for (index, strip) in pixels.chunks(rows * stride).enumerate() {
        connection
            .put_image(
                ImageFormat::Z_PIXMAP,
                pixmap.pixmap(),
                gc.gcontext(),
                width,
                (strip.len() / stride) as u16,
                0,
                (index * rows) as i16,
                0,
                depth,
                strip,
            )
            .map_err(protocol_error(op))?
            .check()
            .map_err(protocol_error(op))?;
    }
    connection
        .change_window_attributes(
            window,
            &ChangeWindowAttributesAux::new().background_pixmap(pixmap.pixmap()),
        )
        .map_err(protocol_error(op))?
        .check()
        .map_err(protocol_error(op))?;
    Ok(true)
}
