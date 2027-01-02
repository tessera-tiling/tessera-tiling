// SPDX-License-Identifier: GPL-3.0-or-later
//! The chips of the preference pages show their whole name: at the window's minimum width in
//! the longest locale the German chips of the About page (the facts under the version) wrap
//! their title instead of being cut.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread, which
//! libtest never gives a test. The window is opened through the application's own preferences
//! action, then made fully transparent and click-through before the run loop can draw it, so
//! it never shows in the logged-in session; it is closed at the end.
//! `TesseraChipButton` is part of the page-test surface; update this test when peer class changes.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;

    use crate::common::cut_text::text_is_cut;
    use crate::common::settle;
    use crate::new_pages::*;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSBox, NSStackView, NSTextField, NSView};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::{OpenWindows, navigation::SectionId};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// A chip of the pages: the class the peer builds a button chip with, or a tag pill (a
    /// stack over a surface that arranges one text field).
    fn is_chip(view: &NSView) -> bool {
        if view.class().name().to_string_lossy().into_owned() == "TesseraChipButton" {
            return true;
        }
        let Some(stack) = view.downcast_ref::<NSStackView>() else {
            return false;
        };
        let arranged = stack.arrangedSubviews();
        arranged.len() == 1
            && arranged
                .iter()
                .all(|view| view.downcast_ref::<NSTextField>().is_some())
            && view
                .subviews()
                .iter()
                .next()
                .is_some_and(|first| first.downcast_ref::<NSBox>().is_some())
    }

    /// The chips of `content`.
    fn chips(content: &NSView) -> Vec<Retained<NSView>> {
        let mut found = Vec::new();
        find_all(content, &is_chip, &mut found);
        found
    }

    /// The text field of `chip` that shows its title: the chip's own label, the view the
    /// title of the chip is cut in.
    fn title_of(chip: &NSView) -> Option<Retained<NSTextField>> {
        let mut found = Vec::new();
        find_all(
            chip,
            &|view: &NSView| view.downcast_ref::<NSTextField>().is_some(),
            &mut found,
        );
        found
            .into_iter()
            .filter_map(|view| view.downcast::<NSTextField>().ok())
            .next()
    }

    /// The width the title of `label` needs on one line.
    fn needed(label: &NSTextField) -> f64 {
        let Some(cell) = label.cell() else {
            return 0.0;
        };
        cell.cellSizeForBounds(NSRect::new(
            NSPoint::ZERO,
            NSSize::new(100_000.0, 100_000.0),
        ))
        .width
    }
    struct Geometry {
        parent_bounds: NSRect,
        card_bounds: NSRect,
        board_frame: NSRect,
        board_bounds: NSRect,
        intrinsic: NSSize,
        chips: NSRect,
        chips_in_parent: NSRect,
        chips_in_card: NSRect,
    }

    fn union(a: NSRect, b: NSRect) -> NSRect {
        let left = a.origin.x.min(b.origin.x);
        let top = a.origin.y.min(b.origin.y);
        let right = (a.origin.x + a.size.width).max(b.origin.x + b.size.width);
        let bottom = (a.origin.y + a.size.height).max(b.origin.y + b.size.height);
        NSRect::new(
            NSPoint::new(left, top),
            NSSize::new(right - left, bottom - top),
        )
    }

    fn contains(outer: NSRect, inner: NSRect) -> bool {
        let tolerance = 1.0;
        inner.origin.x >= outer.origin.x - tolerance
            && inner.origin.y >= outer.origin.y - tolerance
            && inner.origin.x + inner.size.width <= outer.origin.x + outer.size.width + tolerance
            && inner.origin.y + inner.size.height <= outer.origin.y + outer.size.height + tolerance
    }

    fn measure_about(adapter: &AppKitRuntimeAdapter, width: f64) -> Result<Geometry, String> {
        adapter.set_work_area_width_for_test(Some(width as u32));
        let window = present(adapter, SectionId::About);
        let content_height = window
            .contentView()
            .expect("the window has content")
            .bounds()
            .size
            .height;
        window.setContentSize(NSSize::new(width, content_height));
        settle(&window);
        window
            .contentView()
            .expect("the window has content")
            .layoutSubtreeIfNeeded();
        let measurement = (|| {
            let content = window
                .contentView()
                .ok_or_else(|| "the About window has no content".to_owned())?;
            let language_chip = chips(&content)
                .into_iter()
                .find(|chip| {
                    title_of(chip).is_some_and(|label| {
                        label.stringValue().to_string() == "Português (Brasil)"
                    })
                })
                .ok_or_else(|| "the About page has no Português (Brasil) chip".to_owned())?;
            // SAFETY: this harness runs on AppKit's main thread; `language_chip` is a live view.
            let mut ancestor = unsafe { language_chip.superview() };
            let board = loop {
                let Some(view) = ancestor else {
                    return Err("the language chip has no TesseraWrapBoard ancestor".to_owned());
                };
                if view.class().name().to_bytes() == b"TesseraWrapBoard" {
                    break view;
                }
                // SAFETY: this harness runs on AppKit's main thread; `view` is a live view.
                ancestor = unsafe { view.superview() };
            };
            // SAFETY: this harness runs on AppKit's main thread; `board` is a live view.
            let parent = unsafe { board.superview() }
                .ok_or_else(|| "the wrapping board has no parent".to_owned())?;
            let card = card_of(&language_chip)
                .ok_or_else(|| "the language chip has no preferences card".to_owned())?;
            let mut chip_rects = chips(&board)
                .into_iter()
                .map(|chip| chip.convertRect_toView(chip.bounds(), Some(&board)));
            let mut chip_union = chip_rects
                .next()
                .ok_or_else(|| "the language chip's wrapping board has no chips".to_owned())?;
            for rect in chip_rects {
                chip_union = union(chip_union, rect);
            }
            Ok(Geometry {
                parent_bounds: parent.bounds(),
                card_bounds: card.bounds(),
                board_frame: board.frame(),
                board_bounds: board.bounds(),
                intrinsic: board.intrinsicContentSize(),
                chips: chip_union,
                chips_in_parent: board.convertRect_toView(chip_union, Some(&parent)),
                chips_in_card: board.convertRect_toView(chip_union, Some(&card)),
            })
        })();
        window.close();
        measurement
    }

    /// Measures the reported Portuguese chip at the wide report and compact control widths.
    fn the_about_chip_geometry_is_measured(adapter: &Session) {
        adapter.switch_to("pt-BR");
        let mut initial_model = model(&adapter.state);
        initial_model.about.language = "Português (Brasil)".to_owned();
        let snapshot = Rc::clone(&adapter.state);
        adapter.adapter.configure_preferences(
            initial_model,
            Rc::new(move || {
                let mut model = model(&snapshot);
                model.about.language = "Português (Brasil)".to_owned();
                model
            }),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_| Ok(())),
        );

        let mut problems = Vec::new();
        for width in [1120.0, 430.0] {
            match measure_about(&adapter.adapter, width) {
                Ok(geometry) => {
                    let chip_top = geometry.chips.origin.y - geometry.board_bounds.origin.y;
                    let chip_bottom = chip_top + geometry.chips.size.height;
                    let tolerance = 1.0;
                    let intrinsic_covers = chip_top >= -tolerance
                        && chip_bottom <= geometry.intrinsic.height + tolerance;
                    let frame_covers = chip_top >= -tolerance
                        && chip_bottom <= geometry.board_frame.size.height + tolerance
                        && geometry.board_frame.size.height + tolerance
                            >= geometry.intrinsic.height;
                    let parent_covers = contains(geometry.parent_bounds, geometry.chips_in_parent);
                    let card_covers = contains(geometry.card_bounds, geometry.chips_in_card);
                    let mut classification = Vec::new();
                    if !intrinsic_covers {
                        classification.push("board intrinsic height under-measures chips");
                    }
                    if !frame_covers {
                        classification
                            .push("assigned board frame misses intrinsic height or chips");
                    }
                    if !parent_covers {
                        classification.push("immediate parent bounds miss chips");
                    }
                    if !card_covers {
                        classification.push("preferences card bounds miss chips");
                    }
                    if !classification.is_empty() {
                        problems.push(format!(
                            "width {width:.0}pt (intrinsic {:?}, board {:?}, chips {:?}): {}",
                            geometry.intrinsic,
                            geometry.board_frame.size,
                            geometry.chips.size,
                            classification.join(", ")
                        ));
                    }
                }
                Err(problem) => problems.push(format!("width {width:.0}pt: {problem}")),
            }
        }
        assert!(
            problems.is_empty(),
            "About chip geometry problems:\n{}",
            problems.join("\n")
        );
    }
    /// The chips of the About page show their whole name in German: the title wraps in the
    /// chip instead of being cut at the minimum width.
    fn the_chip_titles_are_not_cut(adapter: &Session) {
        adapter.switch_to("de");
        let mut problems = Vec::new();
        for section in [SectionId::About] {
            let window = present(adapter, section);
            settle(&window);
            let content = window.contentView().expect("the window has content");
            let chips = chips(&content);
            assert!(!chips.is_empty(), "{section:?} shows no chip to measure");
            for chip in &chips {
                let label = title_of(chip).expect("a chip draws its title in its own label");
                let title = label.stringValue().to_string();
                let cut = text_is_cut(&label) || clipped_by_ancestors(&label);
                println!(
                    "{section:?}: the chip \"{title}\": the button {} pt, the title {} pt, the text needs {} pt, cut: {cut}",
                    chip.frame().size.width,
                    label.frame().size.width,
                    needed(&label)
                );
                if cut {
                    problems.push(format!(
                        "{section:?}: the chip \"{title}\" is cut (the title is {} pt wide, the button {} pt)",
                        label.frame().size.width,
                        chip.frame().size.width
                    ));
                }
            }
            window.close();
        }
        assert!(
            problems.is_empty(),
            "the chips are cut:\n{}",
            problems.join("\n")
        );
    }

    pub fn main() {
        let cases: [Case; 2] = [
            ("the_chip_titles_are_not_cut", the_chip_titles_are_not_cut),
            (
                "the_about_chip_geometry_is_measured",
                the_about_chip_geometry_is_measured,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
