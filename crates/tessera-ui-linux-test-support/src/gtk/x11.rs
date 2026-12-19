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
