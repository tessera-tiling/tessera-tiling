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
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSView, NSViewFrameDidChangeNotification,
    };
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSSize};
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::navigation::SectionId;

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
        page.setFrameSize(NSSize::new(890.0, 700.0));
        page.layoutSubtreeIfNeeded();
        fitted.fit();
        page.layoutSubtreeIfNeeded();
        let sizes = sizes.borrow();
        assert!(
            sizes.iter().filter(|&&(_, width, _)| width > 0.0).count() >= 2,
            "the pictures of both cards were sized: {sizes:?}"
        );
        let room = 890.0;
        assert!(
            sizes.iter().all(|&(_, width, _)| width <= room),
            "a picture was sized past the {room} points of the window: {sizes:?}"
        );
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
