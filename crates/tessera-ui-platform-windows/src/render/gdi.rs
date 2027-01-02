// SPDX-License-Identifier: GPL-3.0-or-later
//! GDI drawing guards: objects deleted on drop, objects selected into a device context
//! and selected back on drop, and the text drawing every owner-drawn surface goes
//! through (<https://learn.microsoft.com/en-us/windows/win32/gdi/windows-gdi>).

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    DRAW_TEXT_FORMAT, DeleteDC, DeleteObject, DrawTextW, HDC, HGDIOBJ,
};

use tessera_ui_tables::windows::Win32Translation;

/// GDI object deleted on drop.
pub struct Owned(pub HGDIOBJ);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the handle was created by this crate and is not selected into a live
        // DC any more: a `Selection` is declared after its object and drops first.
        let _ = unsafe { DeleteObject(self.0) };
    }
}

/// Memory device context deleted on drop.
pub struct Dc(pub HDC);

impl Drop for Dc {
    fn drop(&mut self) {
        // SAFETY: the DC was created by `CreateCompatibleDC` in this crate.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

/// `DrawTextW` that draws nothing for an empty `text`: an empty slice points at a dangling
/// address that `DrawTextW` dereferences (access violation in the interactive session).
///
/// # Safety
/// `dc` must be a live device context and `rect` a valid pointer.
pub unsafe fn draw_text(
    dc: HDC,
    text: &mut [u16],
    rect: *mut RECT,
    format: DRAW_TEXT_FORMAT,
) -> i32 {
    if text.is_empty() {
        return 0;
    }
    // SAFETY: guaranteed by the caller; `text` is not empty.
    unsafe { DrawTextW(dc, text, rect, format) }
}

/// The first of the variable face and the fallback that `installed` reports present.
fn pick_face(installed: impl Fn(&str) -> bool) -> &'static str {
    tessera_ui::toolkit::component::preferred_font(
        Win32Translation::VARIABLE_FACE,
        Win32Translation::FALLBACK_FACE,
        installed,
    )
}

unsafe extern "system" fn face_enumerated(
    _: *const windows::Win32::Graphics::Gdi::LOGFONTW,
    _: *const windows::Win32::Graphics::Gdi::TEXTMETRICW,
    _: u32,
    found: windows::Win32::Foundation::LPARAM,
) -> i32 {
    // SAFETY: `found` is the `bool` `face_installed` passes, alive for the enumeration.
    unsafe { *(found.0 as *mut bool) = true };
    0
}

/// Whether a font family named `face` is installed.
fn face_installed(face: &str) -> bool {
    use windows::Win32::Foundation::LPARAM;
    use windows::Win32::Graphics::Gdi::{
        DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, LOGFONTW, ReleaseDC,
    };
    let mut query = LOGFONTW {
        lfCharSet: DEFAULT_CHARSET,
        ..Default::default()
    };
    for (slot, unit) in query.lfFaceName.iter_mut().zip(face.encode_utf16()) {
        *slot = unit;
    }
    let mut found = false;
    // SAFETY: the screen DC lives for the call; `found` outlives the synchronous enumeration.
    unsafe {
        let hdc = GetDC(None);
        EnumFontFamiliesExW(
            hdc,
            &query,
            Some(face_enumerated),
            LPARAM(&raw mut found as isize),
            0,
        );
        ReleaseDC(None, hdc);
    }
    found
}

/// The text face of the HUD: Segoe UI Variable Text where installed, else Segoe UI.
pub fn body_face() -> &'static str {
    static FACE: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| pick_face(face_installed));
    *FACE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_face_when_installed() {
        let families = ["Segoe UI", "Segoe UI Variable Text"];
        assert_eq!(
            pick_face(|f| families.contains(&f)),
            Win32Translation::VARIABLE_FACE
        );
    }

    #[test]
    fn falls_back_to_segoe_ui() {
        let families = ["Segoe UI", "Arial"];
        assert_eq!(
            pick_face(|f| families.contains(&f)),
            Win32Translation::FALLBACK_FACE
        );
    }
}
