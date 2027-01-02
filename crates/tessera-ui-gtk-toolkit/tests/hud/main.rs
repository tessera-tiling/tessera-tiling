// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The GTK HUD: its text, its window size and placement, its focus and the first frame it paints.
//! One test target, one `mod` per area.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test hud -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;
#[path = "../support/test_env.rs"]
mod test_env;

use gtk4::gdk::prelude::DisplayExt;

mod a11y_hud_label_truncation;
mod actions;
use tessera_ui_linux_test_support::hud::child;
mod hud_above;
mod hud_badge_room;
tessera_ui_linux_test_support::hud_capture_tests!();
mod hud_card_gnome;
mod hud_card_wm_shadow;
mod hud_device_pixels;
mod hud_focus;
mod hud_native_window_size;
mod hud_smoke;
mod hud_swap_playback;
mod hud_text_room;
mod hud_workarea;

/// The work area the core names before every announcement; the library picks no screen.
fn work_area() -> tessera_core::geometry::Rect {
    tessera_core::geometry::Rect::new(0, 0, 3840, 2000).expect("a work area")
}

/// The compositor states a capture covers: the display as the profile leaves it, then with
/// `picom` owning the compositing selection. Each half runs only where it can exist: the
/// profile state needs a display no compositor owns (else a `skip`: the environment's
/// answer), the picom half needs `picom` (else an `unrun`).
fn compositing_modes(test: &str) -> Vec<bool> {
    let mut modes = Vec::new();
    if gtk4::gdk::Display::default()
        .expect("a display")
        .is_composited()
    {
        test_env::skip(
            test,
            "the display has a compositor (the as-profiled half needs the x11 gate)",
        );
    } else {
        modes.push(false);
    }
    if !test_env::tool_installed("picom") {
        test_env::unrun(test, "picom", "picom not installed (compositor-on half)");
    } else {
        modes.push(true);
    }
    modes
}

/// The compositor of one capture, owned until the test ends; `None` captures without one.
fn compositor_for(composited: bool) -> Option<support::Compositor> {
    composited.then(support::Compositor::start)
}

/// Hands the HUD the session's opaque-background port, so an unpainted card reads as its
/// colour rather than the root window's.
fn install_background(hud: &tessera_ui_gtk_toolkit::GtkHud) {
    hud.set_background_slot(std::rc::Rc::new(std::cell::RefCell::new(Some(
        std::rc::Rc::new(XBackground(
            x11rb::connect(None).expect("the test display").0,
        )),
    ))));
}

/// Stands in for the session's backend (this crate depends on none): the same core-protocol
/// request `tessera-backend-x11` sends, on the test display's default 24-bit visual.
struct XBackground(x11rb::rust_connection::RustConnection);

impl tessera_ui::stacking::WindowBackground for XBackground {
    fn set_background_image(
        &self,
        window: tessera_core::layout::WindowId,
        width: u16,
        height: u16,
        pixels: &[u8],
    ) -> tessera_ui::stacking::BackgroundOutcome {
        use x11rb::protocol::xproto::{
            ChangeWindowAttributesAux, ConnectionExt, CreateGCAux, GcontextWrapper, ImageFormat,
            PixmapWrapper,
        };
        let window = u32::try_from(window.raw()).unwrap();
        let depth = self.0.get_geometry(window).unwrap().reply().unwrap().depth;
        let pixmap = PixmapWrapper::create_pixmap(&self.0, depth, window, width, height).unwrap();
        let gc = GcontextWrapper::create_gc(&self.0, pixmap.pixmap(), &CreateGCAux::new()).unwrap();
        self.0
            .put_image(
                ImageFormat::Z_PIXMAP,
                pixmap.pixmap(),
                gc.gcontext(),
                width,
                height,
                0,
                0,
                0,
                depth,
                pixels,
            )
            .unwrap()
            .check()
            .unwrap();
        self.0
            .change_window_attributes(
                window,
                &ChangeWindowAttributesAux::new().background_pixmap(pixmap.pixmap()),
            )
            .unwrap()
            .check()
            .unwrap();
        tessera_ui::stacking::BackgroundOutcome::Unobserved
    }

    fn set_opaque_background(
        &self,
        window: Option<tessera_core::layout::WindowId>,
        rgb: [u8; 3],
    ) -> tessera_ui::stacking::BackgroundOutcome {
        use tessera_ui::stacking::BackgroundOutcome;
        use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt};
        let Some(window) = window.and_then(|id| u32::try_from(id.raw()).ok()) else {
            return BackgroundOutcome::Unsupported;
        };
        let pixel = u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]);
        let sent = self
            .0
            .change_window_attributes(
                window,
                &ChangeWindowAttributesAux::new().background_pixel(pixel),
            )
            .ok()
            .and_then(|cookie| cookie.check().ok());
        sent.map_or(BackgroundOutcome::Failed, |()| {
            BackgroundOutcome::Unobserved
        })
    }
}
