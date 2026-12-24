// SPDX-License-Identifier: GPL-3.0-or-later
//! GDI text measurement for the WinUI layout code: the width a string asks for at a size and
//! weight, as the system draws it. Nothing is drawn here.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateFontW, DEFAULT_CHARSET,
    DRAW_TEXT_FORMAT, DT_CALCRECT, DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, HDC, HFONT,
    OUT_DEFAULT_PRECIS, SelectObject,
};

use crate::render::gdi::{Dc, Owned, body_face, draw_text};
use crate::util::{BASE_DPI, scale_dpi, wide};

fn font(size: u32, weight: u32, dpi: u32) -> Owned {
    let face = wide(body_face());
    // SAFETY: `face` is a NUL-terminated UTF-16 buffer alive for the call.
    let font: HFONT = unsafe {
        CreateFontW(
            -scale_dpi(size, dpi),
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            windows::core::PCWSTR(face.as_ptr()),
        )
    };
    Owned(font.into())
}

const FLAGS: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_WORDBREAK.0 | DT_NOPREFIX.0);

/// Size of `text` in `font`: one line when it fits `max_width`, else wrapped at it.
fn measure(dc: HDC, font: &Owned, text: &[u16], max_width: i32) -> (i32, i32) {
    let mut buffer = text.to_vec();
    let mut line = RECT::default();
    // SAFETY: `font` is a valid HFONT, `buffer`/`line` are live locals;
    // `DT_CALCRECT` only measures.
    unsafe {
        SelectObject(dc, font.0);
        draw_text(
            dc,
            &mut buffer,
            &mut line,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
    if line.right <= max_width {
        return (line.right, line.bottom);
    }
    let mut wrapped = RECT {
        right: max_width,
        ..Default::default()
    };
    // SAFETY: as above.
    unsafe { draw_text(dc, &mut buffer, &mut wrapped, FLAGS | DT_CALCRECT) };
    (wrapped.right.min(max_width), wrapped.bottom)
}

/// Width in logical pixels of `text` on one line in the body face at `size` pixels: what the
/// WinUI reactor, which has no text measure of its own, asks GDI to lay chips out in lines.
pub fn text_width(text: &str, size: u32, weight: u32) -> u32 {
    text_size(text, size, weight, u32::MAX).0
}

/// Width and height in logical pixels of `text`, one paragraph that wraps at `max_width`.
/// A device context GDI refuses measures nothing (0), the same as `measure`.
pub fn text_size(text: &str, size: u32, weight: u32, max_width: u32) -> (u32, u32) {
    let font = font(size, weight, BASE_DPI);
    let text: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: a memory DC compatible with the screen needs no input.
    let scratch = Dc(unsafe { CreateCompatibleDC(None) });
    let max_width = i32::try_from(max_width).unwrap_or(i32::MAX);
    let (width, height) = measure(scratch.0, &font, &text, max_width);
    (
        u32::try_from(width).unwrap_or_default(),
        u32::try_from(height).unwrap_or_default(),
    )
}
