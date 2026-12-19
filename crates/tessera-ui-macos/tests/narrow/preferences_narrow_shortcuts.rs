// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut recorder never overlaps its name (beside or under it) and the filter stays one segmented control.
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
    use crate::common::settle;

    use crate::narrow_form::*;
    use objc2::{Message, rc::Retained};
    use objc2_app_kit::{NSPopUpButton, NSSegmentedControl, NSTextField, NSView, NSWindow};
    use objc2_foundation::NSString;

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::toolkit::layout::WindowSpec;
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The first text with words, outside `skip`, in the nearest ancestor of `skip` that has one.
    fn text_outside(view: &NSView, skip: &NSView) -> Option<Retained<NSView>> {
        if std::ptr::eq(view, skip) {
            return None;
        }
        if view
            .downcast_ref::<NSTextField>()
            .is_some_and(|field| !field.stringValue().is_empty())
        {
            return Some(view.retain());
        }
        view.subviews()
            .iter()
            .find_map(|child| text_outside(&child, skip))
    }

    fn name_above(recorder: &NSView) -> Option<Retained<NSView>> {
        let mut up = superview(recorder);
        while let Some(row) = up {
            if let Some(name) = text_outside(&row, recorder) {
                return Some(name);
            }
            up = superview(&row);
        }
        None
    }

    /// The name of a shortcut is never covered by its recorder: the name wraps at the width the
    /// controls leave (prototype `.copy { flex: 1 }` beside `.ctl`), or the controls wrap under
    /// it. Either way the two frames do not overlap.
    fn the_shortcut_recorder_never_overlaps_its_name(
        adapter: &AppKitRuntimeAdapter,
    ) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Shortcuts);
        let recorders: Vec<_> = found(&window, "TesseraShortcutRecorder")
            .into_iter()
            .filter(|recorder| !recorder.isHiddenOrHasHiddenAncestor())
            .collect();
        if recorders.is_empty() {
            broken.push("no recorder".to_owned());
        }
        for recorder in &recorders {
            // The row is the first ancestor that holds the name; the core nests the recorder
            // in the controls of the row.
            let Some(name) = name_above(recorder) else {
                continue;
            };
            let (own, named) = (rect(recorder), rect(&name));
            let apart = own.origin.x + own.size.width <= named.origin.x + 0.5
                || named.origin.x + named.size.width <= own.origin.x + 0.5
                || own.max_y() <= named.origin.y + 0.5
                || named.max_y() <= own.origin.y + 0.5;
            if name.downcast_ref::<NSTextField>().is_none() || !apart {
                broken.push("a shortcut's recorder covers its name".to_owned());
                break;
            }
        }
        close(&window);
        broken
    }

    /// The filter is the one segmented control, never a menu, above and at or under
    /// `COMPACT_WIDTH` (the core keeps it on every platform); choosing "All" in either form lists
    /// the same rows, more than the default.
    fn the_shortcut_filter_is_segmented_in_both_forms(
        adapter: &AppKitRuntimeAdapter,
    ) -> Vec<String> {
        let mut broken = Vec::new();
        let localizer = Localizer::with_locale("en");
        let all = NSString::from_str(&localizer.text("ui-shortcuts-filter-all"));
        let shown = |window: &NSWindow, class: &str| {
            found(window, class)
                .into_iter()
                .filter(|view| !view.isHiddenOrHasHiddenAncestor())
                .collect::<Vec<_>>()
        };
        let rows = |window: &NSWindow| shown(window, "TesseraShortcutRecorder").len();
        let compact = WindowSpec::PREFERENCES.compact_width();
        let mut listed = Vec::new();
        for (width, menu) in [(compact + 1, false), (compact - 1, false)] {
            let window = open(adapter, width, SectionId::Shortcuts);
            let segments: Vec<_> = shown(&window, "NSSegmentedControl")
                .into_iter()
                .filter_map(|view| view.downcast::<NSSegmentedControl>().ok())
                .filter(|control| {
                    (0..control.segmentCount()).any(|at| {
                        control
                            .labelForSegment(at)
                            .is_some_and(|label| *label == *all)
                    })
                })
                .collect();
            let menus: Vec<_> = shown(&window, "NSPopUpButton")
                .into_iter()
                .filter_map(|view| view.downcast::<NSPopUpButton>().ok())
                .filter(|popup| popup.indexOfItemWithTitle(&all) >= 0)
                .collect();
            if segments.len() != usize::from(!menu) || menus.len() != usize::from(menu) {
                broken.push(format!(
                    "{width}: {} segmented filters, {} filter menus",
                    segments.len(),
                    menus.len()
                ));
                close(&window);
                continue;
            }
            // `.sc-menu .sel` is `inline-flex`: the menu keeps the width of its options and
            // never spans the page.
            if let Some(popup) = menus.first() {
                let (own, line) = (popup.frame().size.width, window.frame().size.width);
                if own > popup.intrinsicContentSize().width + 1.0 || own * 2.0 > line {
                    broken.push(format!(
                        "{width}: the filter menu is {own} pt in a {line} pt window"
                    ));
                }
            }
            let before = rows(&window);
            // SAFETY: the control's own action and target, sent on the main thread, as a click.
            unsafe {
                if let Some(control) = segments.first() {
                    let at = (0..control.segmentCount())
                        .find(|&at| control.labelForSegment(at).is_some_and(|l| *l == *all))
                        .expect("the filter has All");
                    control.setSelectedSegment(at);
                    control.sendAction_to(control.action(), control.target().as_deref());
                } else if let Some(popup) = menus.first() {
                    popup.selectItemWithTitle(&all);
                    popup.sendAction_to(popup.action(), popup.target().as_deref());
                }
            }
            settle(&window);
            listed.push((before, rows(&window)));
            close(&window);
        }
        if let [wide, compact] = listed.as_slice()
            && (wide != compact || wide.1 <= wide.0)
        {
            broken.push(format!(
                "rows shown (default, All): wide {wide:?}, compact {compact:?}"
            ));
        }
        broken
    }

    /// The menu of a shortcut takes a line of its own under its keys and its button in the compact
    /// form: the core declares it `span_compact: Full` and the board of the controls breaks there.
    fn the_shortcut_menu_takes_its_own_line(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let more = Localizer::with_locale("en").text("ui-shortcuts-more");
        let window = open(adapter, COMPACT, SectionId::Shortcuts);
        let menus: Vec<_> = found(&window, "NSPopUpButton")
            .into_iter()
            .filter(|view| !view.isHiddenOrHasHiddenAncestor())
            .filter_map(|view| view.downcast::<NSPopUpButton>().ok())
            .filter(|popup| {
                popup
                    .titleOfSelectedItem()
                    .is_some_and(|t| t.to_string() == more)
            })
            .collect();
        if menus.is_empty() {
            broken.push("no menu of a shortcut".to_owned());
        }
        for menu in &menus {
            let Some(board) = superview(menu) else {
                continue;
            };
            let menu_view: &NSView = menu;
            let (own, line) = (rect(menu_view), board.subviews());
            let keys = line
                .iter()
                .filter(|view| !std::ptr::eq(&**view, menu_view) && !view.isHidden())
                .map(|view| rect(&view))
                .collect::<Vec<_>>();
            if keys.is_empty() {
                broken.push("the menu is alone in its board".to_owned());
            }
            for other in keys {
                if own.origin.y < other.max_y() - 0.5 && other.origin.y < own.max_y() - 0.5 {
                    broken.push(format!(
                        "menu shares a line: {:?} vs {:?}; board {}",
                        own,
                        other,
                        board.class().name().to_str().unwrap_or("")
                    ));
                    break;
                }
            }
        }
        close(&window);
        broken
    }

    /// At 430 pt no segment of the filter is cut or left out: the core declares the group `wrap`,
    /// so the segments go onto lines inside the control, each cell at least as wide as its
    /// letter and the control inside the window.
    fn the_filter_segments_all_fit_a_narrow_window(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let localizer = Localizer::with_locale("en");
        let all = NSString::from_str(&localizer.text("ui-shortcuts-filter-all"));
        let window = open(adapter, 430, SectionId::Shortcuts);
        let controls: Vec<_> = found(&window, "NSSegmentedControl")
            .into_iter()
            .filter(|view| !view.isHiddenOrHasHiddenAncestor())
            .filter_map(|view| view.downcast::<NSSegmentedControl>().ok())
            .filter(|control| {
                (0..control.segmentCount()).any(|at| {
                    control
                        .labelForSegment(at)
                        .is_some_and(|label| *label == *all)
                })
            })
            .collect();
        if controls.len() != 1 {
            broken.push(format!("{} segmented filters", controls.len()));
        }
        for control in &controls {
            let (frame, line) = (rect(control), rect(&window.contentView().expect("content")));
            if frame.origin.x < -0.5 || frame.origin.x + frame.size.width > line.size.width + 0.5 {
                broken.push(format!("the filter {frame:?} leaves the {line:?} window"));
            }
            let bounds = control.bounds();
            for at in 0..control.segmentCount() {
                // SAFETY: the host-test hook of the control, on the main thread.
                let cell: objc2_foundation::NSRect =
                    unsafe { objc2::msg_send![&**control, tesseraCellAt: at] };
                let label = control.labelForSegment(at).map(|l| l.to_string());
                if cell.size.width + 0.5 < control.widthForSegment(at)
                    || cell.origin.x < bounds.origin.x - 0.5
                    || cell.origin.y < bounds.origin.y - 0.5
                    || cell.origin.x + cell.size.width > bounds.origin.x + bounds.size.width + 0.5
                    || cell.origin.y + cell.size.height > bounds.origin.y + bounds.size.height + 0.5
                {
                    broken.push(format!("segment {label:?} is cut: {cell:?} in {bounds:?}"));
                }
            }
        }
        close(&window);
        broken
    }

    pub fn main() {
        let cases: [Case; 4] = [
            (
                "the_filter_segments_all_fit_a_narrow_window",
                the_filter_segments_all_fit_a_narrow_window,
            ),
            (
                "the_shortcut_recorder_never_overlaps_its_name",
                the_shortcut_recorder_never_overlaps_its_name,
            ),
            (
                "the_shortcut_filter_is_segmented_in_both_forms",
                the_shortcut_filter_is_segmented_in_both_forms,
            ),
            (
                "the_shortcut_menu_takes_its_own_line",
                the_shortcut_menu_takes_its_own_line,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
