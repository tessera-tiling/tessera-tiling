// SPDX-License-Identifier: GPL-3.0-or-later
//! The wide window keeps its form.
//!
//! The preferences window on a work area at or under `COMPACT_WIDTH`, measured on the live
//! AppKit views. No Mac offers such a
//! screen, so the adapter is told a narrower work area (`set_work_area_width_for_test`).
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it. Needs a macOS
//! session with a window server. Each case builds its own adapter; a name on the command line
//! runs only the cases it matches.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {

    use crate::narrow_form::*;

    use tessera_ui::preferences::navigation::SectionId;

    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The wide form still draws them: the compact one is the exception, not the rule.
    fn the_wide_window_keeps_its_form(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(
            adapter,
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width(),
            SectionId::Mouse,
        );
        if sidebar_collapsed(&window) {
            broken.push("the wide window has no sidebar".to_owned());
        }
        if found(&window, "NSImageView").is_empty() {
            broken.push("the wide Mouse page lost its drawings".to_owned());
        }
        close(&window);
        broken
    }

    pub fn main() {
        let cases: [Case; 1] = [(
            "the_wide_window_keeps_its_form",
            the_wide_window_keeps_its_form,
        )];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
