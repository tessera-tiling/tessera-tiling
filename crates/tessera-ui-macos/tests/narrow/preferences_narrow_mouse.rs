// SPDX-License-Identifier: GPL-3.0-or-later
//! The Mouse page has no drawings.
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

    /// No drawing beside the switches of the Mouse page.
    fn the_mouse_page_has_no_drawings(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Mouse);
        // The window holds every page; the Mouse page is the one on show.
        if found(&window, "NSImageView")
            .iter()
            .any(|picture| !picture.isHiddenOrHasHiddenAncestor())
        {
            broken.push("a diagram is drawn on the compact Mouse page".to_owned());
        }
        if found(&window, "NSSwitch").is_empty() {
            broken.push("the Mouse page has no switch".to_owned());
        }
        close(&window);
        broken
    }

    /// Every line of text on the Mouse and About pages is as tall as its text at the
    /// width it is given, at 430 and 1000 pt: a row description in the narrow column wraps to as
    /// many lines as the column asks (none is cut at the first), and a line that fits on one
    /// keeps no room for a second.
    fn every_description_wraps_in_the_narrow_column(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        for section in [SectionId::Mouse, SectionId::About] {
            for width in [430, 1000] {
                let window = open(adapter, width, section);
                let mut shown = 0;
                for label in found(&window, "NSTextField") {
                    let Some(label) = label.downcast_ref::<objc2_app_kit::NSTextField>() else {
                        continue;
                    };
                    if label.isHiddenOrHasHiddenAncestor()
                        || label.isEditable()
                        || label.isBezeled()
                        || label.stringValue().length() == 0
                    {
                        continue;
                    }
                    let Some(cell) = label.cell() else { continue };
                    let frame = label.frame();
                    let room = objc2_foundation::NSRect::new(
                        objc2_foundation::NSPoint::new(0.0, 0.0),
                        objc2_foundation::NSSize::new(frame.size.width, f64::MAX),
                    );
                    let needed = cell.cellSizeForBounds(room).height;
                    shown += 1;
                    if (frame.size.height - needed).abs() > 1.0 {
                        broken.push(format!(
                            "{section:?} at {width}: \"{}\" is {} tall in {} wide, its text \
                             needs {needed}",
                            label.stringValue(),
                            frame.size.height,
                            frame.size.width
                        ));
                    }
                }
                if shown == 0 {
                    broken.push(format!("{section:?} at {width}: no text"));
                }
                close(&window);
            }
        }
        broken
    }

    pub fn main() {
        let cases: [Case; 2] = [
            (
                "the_mouse_page_has_no_drawings",
                the_mouse_page_has_no_drawings,
            ),
            (
                "every_description_wraps_in_the_narrow_column",
                every_description_wraps_in_the_narrow_column,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
