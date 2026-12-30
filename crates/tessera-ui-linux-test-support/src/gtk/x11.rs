// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared X11 test helpers for the GTK tests: picom compositor lifecycle, display discovery,
//! main-loop spinning, window origin queries, and root-window capture.

use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// The display this gate's harness created; read explicitly so the child and
/// its compositor cannot fall back to an ambient `DISPLAY` of another run.
pub fn test_display() -> String {
    std::env::var("TESSERA_TEST_DISPLAY")
        .expect("TESSERA_TEST_DISPLAY is set by the live-session harness or the workspace gate")
}

/// Reports an unavailable keyboard when another X11 client holds its grab.
pub fn require_free_keyboard(test: &str, display: Option<&str>) {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, GrabMode, GrabStatus};
    let (probe, screen) = x11rb::connect(display).unwrap_or_else(|error| {
        tessera_ui_test_support::test_support::test_env::exit_unrun(
            test,
            "X11 display",
            &error.to_string(),
        )
    });
    let root = probe.setup().roots[screen].root;
    let status = probe
        .grab_keyboard(
            false,
            root,
            x11rb::CURRENT_TIME,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
        )
        .expect("keyboard grab request")
        .reply()
        .expect("keyboard grab reply")
        .status;
    if status == GrabStatus::ALREADY_GRABBED {
        tessera_ui_test_support::test_support::test_env::unrun(
            test,
            "keyboard",
            "another client holds the keyboard grab",
        );
    }
    assert_eq!(status, GrabStatus::SUCCESS, "keyboard probe failed");
    probe
        .ungrab_keyboard(x11rb::CURRENT_TIME)
        .expect("release keyboard grab")
        .check()
        .expect("keyboard ungrab");
}

/// `picom` for as long as the value lives: the compositor of the "on" half.
pub struct Compositor(Child);

impl Compositor {
    pub fn start() -> Self {
        // An empty configuration keeps the user's picom.conf out of the run.
        Self(
            Command::new("picom")
                .args(["--config", "/dev/null", "--backend", "xrender"])
                .env("DISPLAY", test_display())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("picom is installed (the compositor of the capture)"),
        )
    }
}

impl Drop for Compositor {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Runs the GTK main context for `span`, so map and frame-clock events are
/// handled while waiting.
pub fn spin(span: Duration) {
    let context = gtk4::glib::MainContext::default();
    let elapsed = std::rc::Rc::new(std::cell::Cell::new(false));
    let flag = elapsed.clone();
    gtk4::glib::timeout_add_local_once(span, move || flag.set(true));
    while !elapsed.get() {
        context.iteration(true);
    }
}

/// The card's absolute origin on the root window, from `xwininfo`.
pub fn origin(id: impl std::fmt::Display) -> (u32, u32) {
    super::xwininfo_origin(id)
}

/// Raw RGB of `width` × `height` root pixels at `x`,`y`.
pub fn capture(x: u32, y: u32, width: u32, height: u32) -> Vec<u8> {
    let out = Command::new("import")
        .args(["-window", "root", "-crop"])
        .arg(format!("{width}x{height}+{x}+{y}"))
        .args(["+repage", "-depth", "8", "rgb:-"])
        .output()
        .expect("import (ImageMagick) runs");
    assert!(out.status.success(), "import failed: {out:?}");
    assert_eq!(out.stdout.len(), (width * height * 3) as usize);
    out.stdout
}

/// Check both looks against the same displayed pixels. A widget snapshot would
/// repaint the very damage left by the previous allocation.
pub fn assert_spacing_after_resize(open: &super::OpenPreferences) {
    use gtk4::prelude::*;
    use tessera_ui_gtk_toolkit::preferences::hold_width;

    assert_eq!(std::env::var("DISPLAY").unwrap(), test_display());
    let window = &open.window;
    assert_eq!(window.scale_factor(), 1);
    let page = open.page(tessera_ui::SectionId::Spacing);
    let title = tessera_i18n::Localizer::with_locale("en").text("ui-section-spacing-screen-edges");
    for width in [1120, 430] {
        hold_width(window, width);
        super::settle_until("spacing window reached requested width", || {
            window.width() == width
        });
        spin(Duration::from_millis(500));
        assert_eq!(window.width(), width);
        let picture = super::find_widget(&page, &|w| {
            w.has_css_class("spacing-preview") && w.is_mapped()
        })
        .expect("mapped spacing preview");
        let heading = super::find_widget(&page, &|w| {
            w.is_mapped()
                && w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| label.text().as_str() == title.as_str())
        })
        .expect("mapped screen edges heading")
        .downcast::<gtk4::Label>()
        .unwrap();
        // The page scrolls: bring the heading into the window before its pixels are read.
        let below = heading.compute_bounds(window).unwrap();
        let hidden = below.y() + below.height() - window.height() as f32;
        if hidden > 0.0 {
            // A scrolled window that is as tall as its content moves nothing: take the one around it.
            let offset = std::iter::successors(heading.parent(), |widget| widget.parent())
                .filter_map(|widget| widget.downcast::<gtk4::ScrolledWindow>().ok())
                .map(|scroller| scroller.vadjustment())
                .find(|offset| offset.upper() > offset.page_size())
                .expect("the page scrolls");
            offset.set_value(offset.value() + f64::from(hidden.ceil()));
            spin(Duration::from_millis(200));
        }
        let frame = picture.compute_bounds(window).unwrap();
        let bottom = frame.y() + frame.height();
        let text = heading.compute_bounds(window).unwrap();
        assert!(text.y() >= bottom + 9.0 && text.height() > 0.0);
        assert!(
            text.y() + text.height() <= window.height() as f32,
            "{width}px: heading {text:?} in a window {}px high",
            window.height()
        );
        assert!(!heading.layout().is_ellipsized());

        let surface = window
            .surface()
            .and_downcast::<gdk4_x11::X11Surface>()
            .unwrap();
        let (x, y) = origin(surface.xid());
        let (dx, dy) = window.surface_transform();
        let left = x + (dx + f64::from(frame.x())).round() as u32;
        let top = y + (dy + f64::from(bottom)).round() as u32;
        assert!(picture.width() > 16 && picture.height() > 0);
        let gap = capture(left + 8, top + 1, picture.width() as u32 - 16, 8);
        let background = &gap[gap.len() - 3..];
        for (index, pixel) in gap.as_chunks::<3>().0.iter().enumerate() {
            assert_eq!(pixel, background, "{width}px: ink at gap pixel {index}");
        }
        // Even a full repaint must not mask a constant height request.
        let height = |w| picture.measure(gtk4::Orientation::Vertical, w).1;
        assert!(
            height(picture.width() / 2) < height(picture.width()),
            "{width}px: fixed preview height"
        );
    }
}
