// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use tessera_backend::{BackendError, DiagnosticCode, OperationResult, WindowId};
use tessera_backend_test_support::FakeClock;
use tessera_backend_x11::TracedSession;
use tessera_ui::stacking::{BackgroundOutcome, WindowBackground};
use tessera_ui_gtk_toolkit::GtkHud;

tessera_ui_linux_test_support::hud_capture_tests!();

struct SessionBackground(TracedSession);

impl WindowBackground for SessionBackground {
    fn set_background_image(
        &self,
        window: WindowId,
        width: u16,
        height: u16,
        pixels: &[u8],
    ) -> BackgroundOutcome {
        let facet = self.0.driver().window_background().expect("X11 background");
        assert!(matches!(
            facet
                .set_background_image(window, width, height, pixels)
                .expect("install card"),
            OperationResult::Partial {
                detail: DiagnosticCode::IncompleteObservation,
                ..
            }
        ));
        BackgroundOutcome::Unobserved
    }

    fn set_opaque_background(&self, window: Option<WindowId>, rgb: [u8; 3]) -> BackgroundOutcome {
        let Some(window) = window else {
            return BackgroundOutcome::Unsupported;
        };
        let Some(facet) = self.0.driver().window_background() else {
            return BackgroundOutcome::Unsupported;
        };
        match facet.set_opaque_background(window, rgb) {
            Ok(OperationResult::Applied { .. }) => BackgroundOutcome::Applied,
            Ok(OperationResult::Partial {
                detail: DiagnosticCode::IncompleteObservation,
                ..
            }) => BackgroundOutcome::Unobserved,
            Ok(OperationResult::Unsupported { .. })
            | Err(BackendError::UnsupportedOperation { .. }) => BackgroundOutcome::Unsupported,
            Ok(_) | Err(_) => BackgroundOutcome::Failed,
        }
    }
}

fn install_background(hud: &GtkHud) {
    let session = tessera_backend_x11::open_traced_session(Arc::new(FakeClock::new()))
        .expect("a live xfwm4 session");
    hud.set_background_slot(Rc::new(RefCell::new(Some(Rc::new(SessionBackground(
        session,
    ))))));
}

fn work_area() -> tessera_core::geometry::Rect {
    tessera_core::geometry::Rect::new(0, 0, 3840, 2000).expect("a work area")
}

/// The compositor states the profile can show: a session whose manager composites on its own
/// (xfwm4 on the xfce profile) cannot run without one and needs no picom for the other.
/// GDK reads the compositor when the display opens, so the parent's display is the ambient one.
fn compositing_modes(_test: &str) -> Vec<bool> {
    if ambient_compositing() {
        vec![true]
    } else {
        vec![false, true]
    }
}

/// The picom of the `composited` mode, none when the session composites by itself.
fn compositor_for(composited: bool) -> Option<crate::ui_and_parity::support::Compositor> {
    (composited && !ambient_compositing()).then(crate::ui_and_parity::support::Compositor::start)
}

fn ambient_compositing() -> bool {
    gtk4::init().expect("GTK display is available");
    gtk4::prelude::DisplayExt::is_composited(&gtk4::gdk::Display::default().expect("a display"))
}
