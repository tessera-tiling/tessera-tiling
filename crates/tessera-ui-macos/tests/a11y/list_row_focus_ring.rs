// SPDX-License-Identifier: GPL-3.0-or-later
//! The focus ring of a row of "Your cycle" is whole and belongs to the keyboard: after a key its
//! four sides are drawn in the window, after a click none is.
//!
//! `harness = false`: the views only exist on the process main thread. The window stays unseen and
//! gets its events in the process; nothing is posted to the system.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSBox, NSColor, NSColorSpace, NSEvent, NSEventModifierFlags, NSEventType,
        NSForegroundColorAttributeName, NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::{NSPoint, NSString};
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_test_support::conformance::{RowRing, assert_row_ring_conforms};

    use crate::common::{channels, mac_model, settle, window_over};

    /// The rows of the cycle, in order: the first view of the page shown that holds rows.
    fn cycle_rows(view: &NSView) -> Option<Vec<Retained<NSView>>> {
        if view.isHidden() {
            return None;
        }
        let rows: Vec<Retained<NSView>> = view
            .subviews()
            .iter()
            .filter(|row| row.class().name().to_bytes() == b"TesseraTurningStack")
            .collect();
        if rows.len() > 2 {
            return Some(rows);
        }
        view.subviews().iter().find_map(|child| cycle_rows(&child))
    }

    fn rows(window: &NSWindow) -> Vec<Retained<NSView>> {
        cycle_rows(&window.contentView().expect("content")).expect("the page shows the cycle")
    }

    /// Whether the window draws the colour of the focus `inset` points inside each side of `row`:
    /// top, right, bottom, left, at a quarter, the middle and three quarters of the side.
    fn sides(window: &NSWindow, row: &NSView, dark: bool, inset: f64) -> [bool; 4] {
        let content = window.contentView().expect("content");
        let all = content.bounds();
        let bitmap = content
            .bitmapImageRepForCachingDisplayInRect(all)
            .expect("a bitmap of the window");
        content.cacheDisplayInRect_toBitmapImageRep(all, &bitmap);
        #[allow(clippy::cast_precision_loss)]
        let scale = bitmap.pixelsWide() as f64 / all.size.width;
        let [r, g, b] = tessera_ui::accent::legible_user_accent(dark)
            .expect("the test chose an accent")
            .map(|c| f64::from(c) / 255.0);
        let wanted = channels(
            &NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)
                .colorUsingColorSpace(&bitmap.colorSpace())
                .expect("the focus colour in the colour space of the bitmap"),
        );
        let frame = row.convertRect_toView(row.bounds(), Some(&content));
        let (left, width) = (frame.origin.x, frame.size.width);
        // A bitmap counts from the top.
        let top = if content.isFlipped() {
            frame.origin.y
        } else {
            all.size.height - frame.origin.y - frame.size.height
        };
        let height = frame.size.height;
        let drawn = |x: f64, y: f64| {
            #[allow(clippy::cast_possible_truncation)]
            let pixel = bitmap
                .colorAtX_y((x * scale) as isize, (y * scale) as isize)
                .expect("a pixel of the window");
            channels(&pixel)
                .iter()
                .zip(wanted)
                .all(|(found, wanted)| (found - wanted).abs() <= 6)
        };
        let along = [0.25, 0.5, 0.75];
        [
            along.iter().all(|at| drawn(left + at * width, top + inset)),
            along
                .iter()
                .all(|at| drawn(left + width - inset, top + at * height)),
            along
                .iter()
                .all(|at| drawn(left + at * width, top + height - inset)),
            along
                .iter()
                .all(|at| drawn(left + inset, top + at * height)),
        ]
    }

    /// The box around `row`: the first card over it.
    fn box_of(row: &NSView) -> Retained<NSBox> {
        let mut up = Some(row.retain());
        while let Some(view) = up {
            if let Some(card) = view.downcast_ref::<NSBox>() {
                return card.retain();
            }
            // SAFETY: a plain getter of a view of the window, on the main thread.
            up = unsafe { view.superview() };
        }
        panic!("the rows of the cycle stand in a box");
    }

    /// The colour the window draws `from_left` and `from_top` points inside the corner of `view`
    /// at the upper left.
    fn near_corner(window: &NSWindow, view: &NSView, from_left: f64, from_top: f64) -> [i32; 3] {
        channels(&painted(window, view, from_left, from_top))
    }

    /// The colour behind [`near_corner`], in the colour space of the window.
    fn painted(window: &NSWindow, view: &NSView, x: f64, y: f64) -> Retained<NSColor> {
        let content = window.contentView().expect("content");
        let all = content.bounds();
        let bitmap = content
            .bitmapImageRepForCachingDisplayInRect(all)
            .expect("a bitmap of the window");
        content.cacheDisplayInRect_toBitmapImageRep(all, &bitmap);
        #[allow(clippy::cast_precision_loss)]
        let scale = bitmap.pixelsWide() as f64 / all.size.width;
        let frame = view.convertRect_toView(view.bounds(), Some(&content));
        let top = if content.isFlipped() {
            frame.origin.y
        } else {
            all.size.height - frame.origin.y - frame.size.height
        };
        #[allow(clippy::cast_possible_truncation)]
        let (x, y) = (
            ((frame.origin.x + x) * scale) as isize,
            ((top + y) * scale) as isize,
        );
        bitmap.colorAtX_y(x, y).expect("a pixel of the window")
    }

    /// The corner of the ring that `row` wears.
    fn ring_radius(row: &NSView) -> f64 {
        // SAFETY: the layers of a view of the window, read on the main thread.
        unsafe { row.layer().expect("a layer").sublayers() }
            .expect("the ring is a layer of the row")
            .iter()
            .find(|layer| {
                layer
                    .name()
                    .is_some_and(|name| name.to_string() == "tessera-focus-ring")
            })
            .expect("the row wears the ring")
            .cornerRadius()
    }

    /// The colour of the text under `view` that starts with `words`.
    fn ink_of(view: &NSView, words: &str) -> Option<[i32; 3]> {
        if let Some(label) = view.downcast_ref::<NSTextField>()
            && label.stringValue().to_string().starts_with(words)
        {
            let shown = label.attributedStringValue();
            // SAFETY: the text is not empty, and the key is a constant of AppKit.
            let color = unsafe {
                shown.attribute_atIndex_effectiveRange(
                    NSForegroundColorAttributeName,
                    0,
                    std::ptr::null_mut(),
                )
            };
            let color = color?.downcast::<NSColor>().ok()?;
            return color
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .map(|color| channels(&color));
        }
        view.subviews()
            .iter()
            .find_map(|child| ink_of(&child, words))
    }

    /// Presses the key X, which acts on no row.
    fn key(window: &NSWindow) {
        let text = NSString::from_str("x");
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            NSPoint::new(0.0, 0.0),
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            &text,
            &text,
            false,
            7,
        )
        .expect("a key event");
        window.sendEvent(&event);
        settle(window);
    }

    /// Clicks `row`. A window without the keyboard keeps the first click to itself, so the row gets
    /// the event once more by its own method.
    fn click(window: &NSWindow, row: &NSView) {
        let bounds = row.bounds();
        let middle = NSPoint::new(bounds.size.width / 2.0, bounds.size.height / 2.0);
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDown,
            row.convertPoint_toView(middle, None),
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
        .expect("a mouse event");
        window.sendEvent(&event);
        row.mouseDown(&event);
        settle(window);
    }

    /// The Layouts page in an unseen window that has the keyboard.
    fn layouts_page() -> (AppKitRuntimeAdapter, Retained<NSWindow>) {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let shown = window_over(
            Rc::new(move || mac_model(&localizer)),
            Rc::new(|_| Ok(())),
            SectionId::Layouts,
            MainThreadMarker::new().expect("runner must own the main thread"),
        );
        crate::common::take_focus(&shown.1);
        settle(&shown.1);
        shown
    }

    fn paint(window: &NSWindow, dark: bool) {
        window.setAppearance(
            // SAFETY: the extern statics are AppKit appearance names, valid for the process.
            NSAppearance::appearanceNamed(unsafe {
                if dark {
                    NSAppearanceNameDarkAqua
                } else {
                    NSAppearanceNameAqua
                }
            })
            .as_deref(),
        );
        settle(window);
    }

    /// The rows of the cycle for the shared check of the ring.
    struct Cycle(Retained<NSWindow>);

    impl RowRing for Cycle {
        fn show(&mut self, dark: bool) {
            paint(&self.0, dark);
        }
        fn rows(&self) -> usize {
            rows(&self.0).len()
        }
        fn click(&mut self, row: usize) {
            click(&self.0, &rows(&self.0)[row]);
        }
        fn key(&mut self, row: usize) {
            assert!(self.0.makeFirstResponder(Some(&rows(&self.0)[row])));
            key(&self.0);
        }
        fn size(&self, row: usize) -> (f64, f64) {
            let size = rows(&self.0)[row].bounds().size;
            (size.width, size.height)
        }
        fn pixel(&self, row: usize, x: f64, y: f64) -> [u8; 3] {
            let color = painted(&self.0, &rows(&self.0)[row], x, y)
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("a pixel in sRGB");
            channels(&color).map(|channel| u8::try_from(channel).expect("a colour channel"))
        }
    }

    /// The first and the last row, by the check every provider passes.
    pub fn conforms() {
        let (_adapter, window) = layouts_page();
        assert_row_ring_conforms(&mut Cycle(window));
    }

    pub fn main() {
        // An accent that is not the blue of the system: the ring takes the chosen one.
        tessera_ui::plugin::notify_accent(Some([0xc2, 0x41, 0x0c]));
        let (_adapter, window) = layouts_page();
        for dark in [false, true] {
            paint(&window, dark);
            let count = rows(&window).len();
            for at in [0, 1, count - 1] {
                click(&window, &rows(&window)[at]);
                let row = &rows(&window)[at];
                assert!(
                    window.firstResponder().is_some_and(|has| std::ptr::eq(
                        &raw const *has,
                        (&raw const **row).cast()
                    )),
                    "row {at}: a click gives the row the keys, not {:?}",
                    window
                        .firstResponder()
                        .map(|has| has.class().name().to_owned())
                );
                for inset in [-1.0, 1.0] {
                    assert_eq!(
                        sides(&window, row, dark, inset),
                        [false; 4],
                        "row {at}, dark {dark}: a click draws the ring at {inset}"
                    );
                }
                assert!(window.makeFirstResponder(Some(row)));
                key(&window);
                let row = &rows(&window)[at];
                assert_eq!(
                    sides(&window, row, dark, 1.0),
                    [true; 4],
                    "row {at}, dark {dark}: top, right, bottom and left of the ring after a key"
                );
                let card = box_of(row);
                assert!(card.cornerRadius() > 6.0, "the box is round");
                // The first row is chosen here: its fill stays inside the round corner.
                if at == 0 {
                    assert_eq!(
                        near_corner(&window, &card, 1.0, 1.0),
                        near_corner(&window, &card, -3.0, -3.0),
                        "dark {dark}: the corner of the box shows the page"
                    );
                }
                let frame = row.convertRect_toView(row.bounds(), Some(&card));
                let parallel = card.cornerRadius() - frame.origin.x;
                assert_eq!(
                    ring_radius(row),
                    if at == 0 { parallel } else { 6.0 },
                    "row {at}, dark {dark}: the corner of the ring"
                );
            }
        }
        // The texts in the accent follow a change of it, as the ring does.
        tessera_ui::plugin::notify_accent(Some([0x2e, 0x7d, 0x32]));
        settle(&window);
        let card = box_of(&rows(&window)[0]);
        for (dark, look) in [
            // SAFETY: the extern statics are AppKit appearance names, valid for the process.
            (false, unsafe { NSAppearanceNameAqua }),
            // SAFETY: as above.
            (true, unsafe { NSAppearanceNameDarkAqua }),
        ] {
            let look = NSAppearance::appearanceNamed(look).expect("a system appearance");
            let wanted = std::cell::Cell::new(None);
            look.performAsCurrentDrawingAppearance(&block2::RcBlock::new(|| {
                let ground = NSColor::controlBackgroundColor()
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .map(|color| {
                        channels(&color)
                            .map(|channel| u8::try_from(channel).expect("a colour channel"))
                    });
                wanted.set(
                    ground
                        .zip(tessera_ui::accent::legible_user_accent(dark))
                        .map(|(ground, accent)| {
                            tessera_ui::accent::AccentPaint::new(accent, dark, ground)
                                .text()
                                .map(i32::from)
                        }),
                );
            }));
            assert!(wanted.get().is_some(), "dark {dark}: an accent is chosen");
            for text in ["Active in", "Add layout"] {
                let found = std::cell::Cell::new(None);
                look.performAsCurrentDrawingAppearance(&block2::RcBlock::new(|| {
                    found.set(ink_of(&card, text));
                }));
                assert_eq!(
                    found.get(),
                    wanted.get(),
                    "{text}, dark {dark}: the accent chosen last"
                );
            }
        }
        println!("test the_ring_of_a_row_is_whole_and_belongs_to_the_keyboard ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}

#[cfg(target_os = "macos")]
pub use native::conforms;
