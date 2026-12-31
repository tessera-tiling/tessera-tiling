// SPDX-License-Identifier: GPL-3.0-or-later
//! While the Areas page lays itself out, no picture of a card is sized for more room than the
//! window has: a measure of the widest card must not reach the player as a size to draw.
//!
//! The page is a view that only exists on the process main thread, so the test has
//! `harness = false`; it needs a macOS session.

#[cfg(target_os = "macos")]
mod native {
    use std::cell::RefCell;
    use std::ptr::NonNull;
    use std::rc::Rc;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSImageView, NSView,
        NSViewFrameDidChangeNotification,
    };
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSSize};
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::navigation::SectionId;

    const WIDE: f64 = 890.0;
    #[cfg(debug_assertions)]
    const NARROW: f64 = 720.0;

    /// The size of a view, in points.
    #[cfg(debug_assertions)]
    type Points = (f64, f64);

    #[cfg(debug_assertions)]
    fn size(view: &NSView) -> Points {
        let size = view.frame().size;
        (size.width, size.height)
    }

    /// The pictures that hold a place on the page, and the boards that measure them.
    #[cfg(debug_assertions)]
    fn parts(page: &NSView) -> (Vec<Retained<NSImageView>>, Vec<Retained<NSView>>) {
        let (mut pictures, mut boards) = (Vec::new(), Vec::new());
        crate::common::walk(page, &mut |view| match view.class().name().to_bytes() {
            b"TesseraPictureView" => {
                if let Ok(picture) = view.retain().downcast::<NSImageView>() {
                    pictures.push(picture);
                }
            }
            b"TesseraWrapBoard" => boards.push(view.retain()),
            _ => {}
        });
        (pictures, boards)
    }

    /// Lays `page` out `width` wide. Every picture whose place changed was told the new size once,
    /// every other was told nothing, and each stands as tall as the size it was told.
    #[cfg(debug_assertions)]
    fn lay_out(page: &NSView, width: f64) -> Vec<Points> {
        use tessera_ui_macos::preferences::pictures::picture_sizes_told_for_native_test as told;
        let (pictures, boards) = parts(page);
        let before: Vec<_> = pictures
            .iter()
            .map(|picture| (size(picture), told(picture)))
            .collect();
        page.setFrameSize(NSSize::new(width, page.frame().size.height));
        for board in &boards {
            board.setNeedsLayout(true);
        }
        page.layoutSubtreeIfNeeded();
        for (picture, (held, heard)) in pictures.iter().zip(&before) {
            let (now, all) = (size(picture), told(picture));
            let new = &all[heard.len()..];
            if now == *held {
                assert!(
                    new.is_empty(),
                    "at {width}: {now:?} did not change, told {new:?}"
                );
            } else {
                assert_eq!(
                    new.len(),
                    1,
                    "at {width}: {held:?} to {now:?}, told {new:?}"
                );
                assert!(
                    (new[0].0 - now.0).abs() < 1.0 && (new[0].1 - now.1).abs() < 1.0,
                    "at {width}: stands {now:?}, told {new:?}"
                );
            }
        }
        let mut sizes: Vec<Points> = pictures.iter().map(|picture| size(picture)).collect();
        for board in &boards {
            sizes.extend(board.subviews().iter().map(|card| size(&card)));
        }
        sizes
    }

    /// The same width again, a narrower one and back: the last gives every picture and every card
    /// the size it had.
    #[cfg(debug_assertions)]
    fn only_settled_sizes_are_told(page: &NSView) {
        let wide = lay_out(page, WIDE);
        assert_eq!(
            wide,
            lay_out(page, WIDE),
            "the same width gives the same sizes"
        );
        let narrow = lay_out(page, NARROW);
        assert_ne!(wide, narrow, "a narrower page has smaller pictures");
        assert_eq!(
            wide,
            lay_out(page, WIDE),
            "the way back gives the sizes of before"
        );
    }

    /// One pass of a narrower board gives each card the height that the next pass keeps.
    #[cfg(debug_assertions)]
    fn one_pass_places_the_cards(page: &NSView) {
        for board in &parts(page).1 {
            let held = board.frame().size;
            board.setFrameSize(NSSize::new(held.width * NARROW / WIDE, held.height));
            let placed =
                || -> Vec<Points> { board.subviews().iter().map(|card| size(&card)).collect() };
            board.layout();
            let first = placed();
            board.layout();
            assert_eq!(
                first,
                placed(),
                "one pass gives a card another height than the next"
            );
        }
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        let sizes: Rc<RefCell<Vec<(usize, f64, f64)>>> = Rc::default();
        let seen = Rc::clone(&sizes);
        let block = RcBlock::new(move |notification: NonNull<NSNotification>| {
            // SAFETY: the centre hands a live notification to its block.
            let object = unsafe { notification.as_ref() }.object();
            if let Some(view) = object.and_then(|object| object.downcast::<NSView>().ok())
                && view.class().name().to_bytes() == b"TesseraPictureView"
            {
                let size = view.frame().size;
                seen.borrow_mut().push((
                    std::ptr::from_ref(&*view) as usize,
                    size.width,
                    size.height,
                ));
            }
        });
        // SAFETY: the block runs on the posting thread, which is the main one for views.
        let _observer = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSViewFrameDidChangeNotification),
                None,
                None,
                &block,
            )
        };

        let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.monitors = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
        model.monitor_move_targets = model.monitors.clone();
        model.monitor_sizes = [(1, (2560, 1440)), (2, (2560, 1440))].into();
        model.focused_output = Some(1);
        model
            .general
            .unavailable
            .insert("workspaces.assignments".to_owned(), "monitors".to_owned());
        // No window: the page is laid out as a view of this width and shows nothing.
        let mut fitted = tessera_ui_macos::page_for_test(model, SectionId::Session, false, mtm);
        let page = fitted.view.clone();
        page.setFrameSize(NSSize::new(WIDE, 700.0));
        page.layoutSubtreeIfNeeded();
        fitted.fit();
        page.layoutSubtreeIfNeeded();
        let sizes = sizes.borrow().clone();
        assert!(
            sizes.iter().filter(|&&(_, width, _)| width > 0.0).count() >= 2,
            "the pictures of both cards were sized: {sizes:?}"
        );
        let room = WIDE;
        assert!(
            sizes.iter().all(|&(_, width, _)| width <= room),
            "a picture was sized past the {room} points of the window: {sizes:?}"
        );
        #[cfg(debug_assertions)]
        only_settled_sizes_are_told(&page);
        #[cfg(debug_assertions)]
        one_pass_places_the_cards(&page);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
