// SPDX-License-Identifier: GPL-3.0-or-later
//! What the layout preview shows follows the clock the core's plan declares: while the clock
//! says the picture moves, the view asks the plan again at the clock's moment on the run loop;
//! when it rests (Reduce motion) or the view leaves its window, it shows the settled picture and
//! stops. The library reads the clock and draws what it says, with no timing rule and no curve
//! of its own.
//!
//! `harness = false`: the views only exist on the process main thread.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common;

    use objc2::MainThreadMarker;
    use objc2::MainThreadOnly;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSBackingStoreType, NSImageView, NSView, NSWindow, NSWindowStyleMask};
    use objc2_core_foundation::{CGPoint as NSPoint, CGRect as NSRect, CGSize as NSSize};
    use tessera_core::layout::LayoutId;
    use tessera_ui::preferences::pages::previews::picture_plan_settled;
    use tessera_ui::toolkit::component::PreviewFrame;
    use tessera_ui::toolkit::drawn::DrawnValues;

    use tessera_ui_macos::preferences::pictures::{show_picture, thumbnail_image};
    use tessera_ui_macos::set_reduce_motion_for_test;
    use tessera_ui_test_support::macos::thumbnail::pixels;

    /// The drawn values the pictures are drawn with.
    const DRAWN: DrawnValues = DrawnValues::DEFAULT;

    /// The size of the picture, in points.
    const SIZE: (f64, f64) = (160.0, 100.0);

    /// The frame of the big sample picture of the Layouts page: it plays its loop.
    const FRAME: PreviewFrame = PreviewFrame {
        layout: Some(LayoutId::Tall),
        aspect: 0.625,
        cap_width: None,
        spacing: None,
        layout_spacing: None,
        windows: None,
        options: None,
    };

    /// The frame of a thumbnail beside a name: it stands still, every window in place.
    const THUMBNAIL: PreviewFrame = PreviewFrame {
        cap_width: Some(SIZE.0),
        ..FRAME
    };
    fn show_raw(view: &NSImageView, frame: PreviewFrame) {
        use tessera_ui::toolkit::component::{NodeKind, TreeNode};
        use tessera_ui::toolkit::factory::{Position, ResolvedNode};
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::toolkit::layout::container_hints;
        let tree = TreeNode::new(
            NodeId::root(Surface::Preferences).child("preview"),
            NodeKind::Preview,
        )
        .with_preview(frame);
        let node = ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Container(container_hints(&tree, false, &DRAWN)),
            &tessera_i18n::Localizer::with_locale("en"),
            std::rc::Rc::new(DRAWN),
        );
        show_picture(view, &node);
    }
    fn show(view: &NSImageView, frame: PreviewFrame) {
        let previous = view.image();
        show_raw(view, frame);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while view.image().is_none_or(|image| {
            previous
                .as_ref()
                .is_some_and(|old| std::ptr::eq(&*image, &**old))
        }) {
            assert!(
                std::time::Instant::now() < deadline,
                "preview frame was not prepared"
            );
            common::spin_for(0.01);
        }
    }
    /// Turns of 0.05 s that reach past the 2.2 s for which an animated picture holds its opening
    /// still. A shorter look takes a picture that is about to move for one at rest.
    const PAST_THE_HOLD: usize = 60;

    /// The pictures `view` shows over `frames` turns of the run loop, the first one straight away.
    fn shown_over(view: &NSImageView, frames: usize) -> Vec<Vec<[u8; 4]>> {
        let mut seen = vec![pixels(&view.image().expect("an image"))];
        for _ in 0..frames {
            common::spin_for(0.05);
            seen.push(pixels(&view.image().expect("an image")));
        }
        seen
    }

    fn preview_view() -> Retained<NSImageView> {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let view = tessera_ui_macos::preferences::pictures::picture_view_for_native_test(mtm);
        #[cfg(debug_assertions)]
        tessera_ui_macos::preferences::pictures::set_picture_visibility_for_native_test(
            &view, true, true,
        );
        view
    }

    fn a_never_attached_view_does_not_prepare() {
        use tessera_ui_macos::preferences::pictures::picture_timer_is_scheduled_for_native_test;
        let view = tessera_ui_macos::preferences::pictures::picture_view_for_native_test(
            MainThreadMarker::new().unwrap(),
        );
        show_raw(&view, FRAME);
        common::spin_for(0.1);
        assert!(view.image().is_none());
        assert!(!picture_timer_is_scheduled_for_native_test(&view));
    }

    fn removing_a_hidden_picture_clears_its_image() {
        use tessera_ui::toolkit::component::{NodeKind, TreeNode};
        use tessera_ui::toolkit::factory::{Position, ResolvedNode};
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::toolkit::layout::container_hints;
        objc2::rc::autoreleasepool(|_| {
            let view = preview_view();
            set_reduce_motion_for_test(Some(true));
            show(&view, FRAME);
            view.setHidden(true);
            let tree = TreeNode::new(
                NodeId::root(Surface::Preferences).child("preview"),
                NodeKind::Preview,
            );
            let node = ResolvedNode::of(
                &tree,
                None,
                0,
                Position::Container(container_hints(&tree, false, &DRAWN)),
                &tessera_i18n::Localizer::with_locale("en"),
                std::rc::Rc::new(DRAWN),
            );
            show_picture(&view, &node);
            assert!(view.image().is_none());
            set_reduce_motion_for_test(None);
        });
    }

    fn an_oversized_preview_does_not_allocate_a_frame() {
        let view = preview_view();
        view.setFrameSize(NSSize::new(20_000.0, 20_000.0));
        show_raw(&view, FRAME);
        assert!(
            view.image().is_none(),
            "an oversized preview must not allocate artwork"
        );
    }

    fn a_hidden_view_does_not_receive_a_frame() {
        let view = preview_view();
        show_raw(&view, FRAME);
        view.setHidden(true);
        common::spin_for(0.3);
        assert!(view.image().is_none(), "a hidden view received artwork");
    }
    fn a_hidden_view_does_not_schedule_a_timer() {
        use objc2_foundation::{NSDefaultRunLoopMode, NSRunLoop};
        let run_loop = NSRunLoop::mainRunLoop();
        // SAFETY: the Foundation run-loop mode is a process-wide immutable constant.
        let mode = unsafe { NSDefaultRunLoopMode };
        let before = run_loop.limitDateForMode(mode);
        let view = preview_view();
        view.setHidden(true);
        show_raw(&view, FRAME);
        let after = run_loop.limitDateForMode(mode);
        assert_eq!(before, after, "a hidden picture scheduled a timer");
    }

    fn a_reshown_view_prepares_its_frame() {
        let view = preview_view();
        show_raw(&view, FRAME);
        view.setHidden(true);
        common::spin_for(0.2);
        view.setHidden(false);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while view.image().is_none() && std::time::Instant::now() < deadline {
            common::spin_for(0.01);
        }
        assert!(
            view.image().is_some(),
            "a reshown preview must prepare its artwork"
        );
    }

    fn ordering_window_out_stops_timer_and_showing_it_restarts() {
        use tessera_ui_macos::preferences::pictures::picture_timer_is_scheduled_for_native_test;
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        // SAFETY: the titled window is created on the main thread.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(200.0, 200.0)),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        let holder = NSView::new(mtm);
        window.setContentView(Some(&holder));
        let view = preview_view();
        holder.addSubview(&view);
        set_reduce_motion_for_test(Some(false));
        if !crate::common::disposable_desktop() {
            crate::common::make_invisible(&window);
        }
        window.orderFront(None);
        show(&view, FRAME);
        assert!(picture_timer_is_scheduled_for_native_test(&view));
        window.orderOut(None);
        common::spin_for(0.1);
        assert!(!picture_timer_is_scheduled_for_native_test(&view));
        window.orderFront(None);
        common::spin_for(0.1);
        assert!(picture_timer_is_scheduled_for_native_test(&view));
        window.orderOut(None);
        set_reduce_motion_for_test(None);
    }

    fn prepared_preview_matches_the_neutral_frame() {
        use objc2_app_kit::{NSAppearanceCustomization, NSWorkspace};
        use tessera_ui::preview::artwork::Playback;
        let view = preview_view();
        set_reduce_motion_for_test(Some(true));
        show(&view, THUMBNAIL);
        let image = view.image().expect("prepared image");
        let size = image.size();
        let dark = tessera_ui_platform_macos::thumbnail::is_dark(&view.effectiveAppearance());
        let high = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
        let expected = THUMBNAIL
            .artwork(&DRAWN, dark, high, size.width, size.height, Playback::Still)
            .expect("neutral artwork")
            .raster(size.width as u32, size.height as u32)
            .expect("neutral pixels");
        let actual = pixels(&image);
        let matches = actual
            .iter()
            .zip(expected.rgba.as_chunks::<4>().0.iter())
            .filter(|(a, e)| {
                let alpha = u16::from(e[3]);
                let expected = [
                    (u16::from(e[0]) * alpha / 255) as u8,
                    (u16::from(e[1]) * alpha / 255) as u8,
                    (u16::from(e[2]) * alpha / 255) as u8,
                    e[3],
                ];
                a.iter().zip(expected).all(|(x, y)| x.abs_diff(y) <= 20)
            })
            .count();
        set_reduce_motion_for_test(None);
        assert!(
            matches * 10 >= actual.len() * 8,
            "prepared preview differs from neutral artwork"
        );
    }

    /// The preview moves on the run loop along the clock the core declares: the picture it shows
    /// changes over time.
    fn the_preview_view_changes_over_time_under_the_clock() {
        set_reduce_motion_for_test(Some(false));
        let view = preview_view();
        show(&view, FRAME);
        let seen = shown_over(&view, PAST_THE_HOLD);
        set_reduce_motion_for_test(None);
        let mut distinct = seen.clone();
        distinct.dedup();
        assert!(
            distinct.len() > 1,
            "the picture stayed the same for {} frames",
            seen.len()
        );
    }

    /// A thumbnail beside a name stands still under the clock, as the plan declares.
    fn the_thumbnail_stays_still_under_the_clock() {
        set_reduce_motion_for_test(Some(false));
        let view = preview_view();
        show(&view, THUMBNAIL);
        let seen = shown_over(&view, PAST_THE_HOLD);
        set_reduce_motion_for_test(None);
        assert!(
            seen.windows(2).all(|pair| pair[0] == pair[1]),
            "the thumbnail moved"
        );
    }

    /// With Reduce Motion the preview shows the settled picture and keeps it.
    fn the_preview_view_stays_still_under_reduce_motion() {
        let view = preview_view();
        set_reduce_motion_for_test(Some(true));
        show(&view, FRAME);
        let settled = pixels(&view.image().expect("settled image"));
        let seen = shown_over(&view, PAST_THE_HOLD);
        set_reduce_motion_for_test(None);
        assert!(
            seen.iter().all(|picture| *picture == settled),
            "the picture moved under Reduce Motion"
        );
    }

    fn a_motion_notification_selects_the_final_still() {
        use objc2_app_kit::{
            NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
        };
        use tessera_ui_macos::preferences::pictures::picture_timer_is_scheduled_for_native_test;
        objc2::rc::autoreleasepool(|_| {
            let reference = preview_view();
            set_reduce_motion_for_test(Some(true));
            show(&reference, FRAME);
            let settled = pixels(&reference.image().unwrap());
            set_reduce_motion_for_test(Some(false));
            let view = preview_view();
            show(&view, FRAME);
            set_reduce_motion_for_test(Some(true));
            // SAFETY: the workspace notification accepts a nil object.
            unsafe {
                NSWorkspace::sharedWorkspace()
                    .notificationCenter()
                    .postNotificationName_object(
                        NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
                        None,
                    );
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while picture_timer_is_scheduled_for_native_test(&view)
                && std::time::Instant::now() < deadline
            {
                common::spin_for(0.01);
            }
            assert!(!picture_timer_is_scheduled_for_native_test(&view));
            assert_eq!(pixels(&view.image().unwrap()), settled);
            set_reduce_motion_for_test(None);
        });
    }

    /// The picture stops being redrawn once its view leaves the window.
    fn the_preview_view_stops_when_it_leaves_its_window() {
        stops_when_it_leaves_its_window(false);
    }

    /// The picture stops even when its view leaves the window before the timer first fires, as
    /// on a busy main thread.
    fn the_preview_view_stops_when_it_leaves_its_window_before_a_tick() {
        stops_when_it_leaves_its_window(true);
    }

    fn stops_when_it_leaves_its_window(before_a_tick: bool) {
        set_reduce_motion_for_test(Some(false));
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        // SAFETY: the window is created and used on the main thread.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(200.0, 200.0)),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        let holder = NSView::new(mtm);
        window.setContentView(Some(&holder));
        let view = preview_view();
        holder.addSubview(&view);
        if !crate::common::disposable_desktop() {
            crate::common::make_invisible(&window);
        }
        window.orderFront(None);
        if before_a_tick {
            show_raw(&view, FRAME);
            view.removeFromSuperview();
            common::spin_for(0.3);
            set_reduce_motion_for_test(None);
            window.orderOut(None);
            assert!(view.image().is_none(), "a hidden view received a frame");
            return;
        }
        show(&view, FRAME);
        let opened = pixels(&view.image().expect("an image"));
        common::wait_until("the picture never moved in its window", || {
            pixels(&view.image().expect("an image")) != opened
        });
        view.removeFromSuperview();
        common::spin_for(0.1);
        let left = pixels(&view.image().expect("an image"));
        common::spin_for(0.3);
        set_reduce_motion_for_test(None);
        assert_eq!(
            pixels(&view.image().expect("an image")),
            left,
            "the picture moved after its view left the window"
        );
        window.orderOut(None);
    }

    fn replacing_an_animation_with_a_still_picture_stops_the_old_timer() {
        set_reduce_motion_for_test(Some(false));
        let view = preview_view();
        show(&view, FRAME);
        common::spin_for(0.1);
        show(&view, THUMBNAIL);
        let still = pixels(&view.image().expect("still image"));
        common::spin_for(0.3);
        assert!(
            pixels(&view.image().expect("still image")) == still,
            "the previous animation replaced the still picture"
        );
        set_reduce_motion_for_test(None);
    }

    #[cfg(debug_assertions)]
    fn replacing_a_running_picture_discards_its_result() {
        use tessera_ui_macos::preferences::pictures::gate_next_picture_for_native_test;
        set_reduce_motion_for_test(Some(true));
        let replacement = PreviewFrame {
            layout: Some(LayoutId::Grid),
            ..THUMBNAIL
        };
        let reference = preview_view();
        show(&reference, replacement);
        let expected = pixels(&reference.image().unwrap());
        let view = preview_view();
        let (started_send, started) = std::sync::mpsc::channel();
        let (release, release_recv) = std::sync::mpsc::channel();
        gate_next_picture_for_native_test(started_send, release_recv);
        show_raw(&view, THUMBNAIL);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while started.try_recv().is_err() {
            assert!(
                std::time::Instant::now() < deadline,
                "old picture job did not start"
            );
            common::spin_for(0.01);
        }
        show_raw(&view, replacement);
        release.send(()).unwrap();
        while view.image().is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "replacement picture did not arrive"
            );
            common::spin_for(0.01);
        }
        assert!(
            pixels(&view.image().unwrap()) == expected,
            "old picture replaced the new picture"
        );
        set_reduce_motion_for_test(None);
    }

    #[cfg(debug_assertions)]
    fn the_first_draw_takes_a_picture_that_is_ready() {
        use tessera_ui::preview::artwork::{PictureCancellation, PictureQueue};
        use tessera_ui_macos::preferences::pictures::gate_next_picture_for_native_test;
        set_reduce_motion_for_test(Some(false));
        let view = preview_view();
        let (started_send, started) = std::sync::mpsc::channel();
        let (release, release_recv) = std::sync::mpsc::channel();
        gate_next_picture_for_native_test(started_send, release_recv);
        show_raw(&view, FRAME);
        started
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the picture job starts");
        assert!(view.image().is_none(), "nothing has arrived yet");
        release.send(()).unwrap();
        // The run loop does not turn from here on: only a draw can take the picture. One worker
        // prepares the pictures in order, so it has sent this one when it reaches the marker.
        let (marker, reached) = std::sync::mpsc::channel();
        assert!(
            PictureQueue::shared()
                .submit(
                    PictureCancellation::default(),
                    || (),
                    move |_| {
                        let _ = marker.send(());
                    }
                )
                .is_ok(),
            "queue marker"
        );
        reached
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the picture is sent");
        assert!(view.image().is_none(), "nothing has drawn yet");
        view.viewWillDraw();
        assert!(view.image().is_some(), "the draw left the place empty");
        set_reduce_motion_for_test(None);
    }

    /// The scan of the system fonts is one per process and this case holds it, so it runs before
    /// every other case of this program.
    #[cfg(debug_assertions)]
    pub fn the_first_draw_is_not_empty_during_the_font_scan() {
        use std::sync::mpsc::{Sender, channel};
        use std::time::{Duration, Instant};
        use tessera_ui::preferences::SessionTerms;
        use tessera_ui::preferences::pages::notices::state::NoticesState;
        use tessera_ui::preferences::window_controller::WindowController;
        use tessera_ui::preview::artwork::{
            PictureCancellation, PictureQueue, gate_font_scan_for_test,
        };
        use tessera_ui::toolkit::id::{NodeId, Surface};
        /// The other cases need the fonts, also when this one fails.
        struct Held(Sender<()>);
        impl Drop for Held {
            fn drop(&mut self) {
                let _ = self.0.send(());
            }
        }
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let passed = common::run_case(mtm, "the first draw during the font scan", || {
            let held = Held(gate_font_scan_for_test());
            // A window starts the scan when its controller is made.
            let window = NodeId::root(Surface::Preferences).child("window");
            let _window = WindowController::new(
                NoticesState::new(window.clone(), window.child("content"), true, false),
                SessionTerms::default(),
                std::rc::Rc::new(tessera_i18n::Localizer::with_locale("en")),
            );
            set_reduce_motion_for_test(Some(true));
            let view = preview_view();
            show_raw(
                &view,
                PreviewFrame {
                    layout: Some(LayoutId::Maximized),
                    ..THUMBNAIL
                },
            );
            // The run loop does not turn: only a draw can take the picture. The marker arrives when
            // the one worker has sent the picture before it.
            let (marker, reached) = channel();
            assert!(
                PictureQueue::shared()
                    .submit(
                        PictureCancellation::default(),
                        || (),
                        move |_| {
                            let _ = marker.send(());
                        }
                    )
                    .is_ok(),
                "queue marker"
            );
            let _ = reached.recv_timeout(Duration::from_secs(5));
            view.viewWillDraw();
            let first = view.image().expect("the draw left the place empty");
            drop(held);
            let deadline = Instant::now() + Duration::from_secs(10);
            while view
                .image()
                .is_some_and(|image| std::ptr::eq(&*image, &*first))
            {
                assert!(Instant::now() < deadline, "the letters did not arrive");
                common::spin_for(0.01);
            }
            let last = view.image().expect("the place keeps a picture");
            assert_eq!(first.size(), last.size(), "the picture changed its size");
            assert!(pixels(&first) != pixels(&last), "nothing was missing");
        });
        set_reduce_motion_for_test(None);
        assert!(passed, "the first draw during the font scan");
    }

    /// The pill of the "+N" badge ends at the corner the plan declares, not at a corner the library
    /// works out from the scene.
    fn the_badge_pill_ends_at_the_corner_the_plan_declares() {
        let plan = LayoutId::ALL
            .iter()
            .filter_map(|&id| {
                let frame = PreviewFrame {
                    layout: Some(id),
                    ..FRAME
                };
                picture_plan_settled(&frame, &DRAWN, SIZE.0, SIZE.1)
            })
            .find(|plan| plan.badge.is_some())
            .expect("a layout picture carries a badge");
        let badge = plan.badge.clone().expect("a badge");
        let scale = plan.fit.scale;
        // Inside the pill, clear of its rounded corner.
        let inside = |corner: (f64, f64), image: &[[u8; 4]]| {
            let x = (plan.fit.left + corner.0 * scale - 8.0) as usize;
            let y = (plan.fit.top + corner.1 * scale - 4.0) as usize;
            image[y * SIZE.0 as usize + x]
        };
        let drawn_at = |corner: (f64, f64)| {
            let mut moved = plan.clone();
            moved.badge.as_mut().expect("a badge").corner = corner;
            pixels(&thumbnail_image(Some(moved), SIZE, DRAWN))
        };
        let declared = drawn_at(badge.corner);
        let pill = inside(badge.corner, &declared);
        // A corner that is not the scene's less `right` and `bottom`.
        let moved = (badge.corner.0 - 30.0, badge.corner.1 - 20.0);
        let shifted = drawn_at(moved);
        assert_eq!(
            inside(moved, &shifted),
            pill,
            "the pill does not end at the declared corner"
        );
        assert_ne!(
            declared, shifted,
            "the declared corner does not move the pill"
        );
    }

    #[cfg(debug_assertions)]
    fn occlusion_transition_stops_and_restarts_picture_timer() {
        use tessera_ui_macos::preferences::pictures::{
            picture_timer_is_scheduled_for_native_test, set_picture_occlusion_for_native_test,
        };
        set_reduce_motion_for_test(Some(false));
        let view = preview_view();
        show(&view, FRAME);
        assert!(picture_timer_is_scheduled_for_native_test(&view));
        set_picture_occlusion_for_native_test(&view, true);
        set_picture_occlusion_for_native_test(&view, false);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while picture_timer_is_scheduled_for_native_test(&view)
            && std::time::Instant::now() < deadline
        {
            common::spin_for(0.01);
        }
        assert!(!picture_timer_is_scheduled_for_native_test(&view));
        set_picture_occlusion_for_native_test(&view, true);
        assert!(picture_timer_is_scheduled_for_native_test(&view));
        view.setHidden(true);
        set_reduce_motion_for_test(None);
    }

    #[cfg(debug_assertions)]
    pub fn visible_frame_does_not_block_a_full_budget_replacement() {
        use tessera_ui_macos::preferences::pictures::set_picture_scale_for_native_test;
        set_reduce_motion_for_test(Some(true));
        let view = preview_view();
        view.setFrameSize(NSSize::new(4096.0, 2048.0));
        set_picture_scale_for_native_test(&view, 1.0);
        let half = PreviewFrame {
            aspect: 0.5,
            ..FRAME
        };
        show_raw(&view, half);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while view.image().is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "first frame did not arrive"
            );
            common::spin_for(0.01);
        }
        let first = view.image().unwrap();
        show_raw(
            &view,
            PreviewFrame {
                aspect: 1.0,
                ..FRAME
            },
        );
        loop {
            let image = view
                .image()
                .expect("replacement must never blank the visible frame");
            if !std::ptr::eq(&*image, &*first) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "replacement did not arrive"
            );
            common::spin_for(0.01);
        }
        set_reduce_motion_for_test(None);
    }

    /// Outside a measure, a new width and a new scale each reach the player: the picture that
    /// follows has their pixels.
    #[cfg(debug_assertions)]
    pub fn a_new_size_or_scale_prepares_another_picture() {
        use tessera_ui_macos::preferences::pictures::{
            picture_sizes_told_for_native_test, set_picture_scale_for_native_test,
        };
        set_reduce_motion_for_test(Some(true));
        let view = preview_view();
        let wait_for = |wide: isize, high: isize| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while view.image().is_none_or(|image| {
                image
                    .representations()
                    .iter()
                    .all(|drawn| (drawn.pixelsWide(), drawn.pixelsHigh()) != (wide, high))
            }) {
                assert!(
                    std::time::Instant::now() < deadline,
                    "no picture of {wide}x{high} pixels, told {:?}",
                    picture_sizes_told_for_native_test(&view)
                );
                common::spin_for(0.01);
            }
        };
        view.setFrameSize(NSSize::new(320.0, 200.0));
        set_picture_scale_for_native_test(&view, 1.0);
        show_raw(&view, FRAME);
        wait_for(320, 200);
        view.setFrameSize(NSSize::new(640.0, 400.0));
        assert_eq!(
            picture_sizes_told_for_native_test(&view),
            [(320.0, 200.0), (640.0, 400.0)],
            "the new size is told at once"
        );
        wait_for(640, 400);
        set_picture_scale_for_native_test(&view, 2.0);
        wait_for(1280, 800);
        set_reduce_motion_for_test(None);
    }

    #[cfg(debug_assertions)]
    pub fn closing_during_preparation_returns_the_reservation() {
        use tessera_ui::preview::artwork::{PREPARED_BYTES_LIMIT, PictureBudget};
        use tessera_ui_macos::preferences::pictures::gate_next_picture_for_native_test;
        set_reduce_motion_for_test(Some(true));
        let (started_send, started) = std::sync::mpsc::channel();
        let (release, release_recv) = std::sync::mpsc::channel();
        let view = preview_view();
        gate_next_picture_for_native_test(started_send, release_recv);
        show_raw(&view, FRAME);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while started.try_recv().is_err() {
            assert!(
                std::time::Instant::now() < deadline,
                "preparation did not start"
            );
            common::spin_for(0.01);
        }
        assert!(
            PictureBudget::shared()
                .reserve(PREPARED_BYTES_LIMIT)
                .is_none()
        );
        drop(view);
        release.send(()).unwrap();
        loop {
            if let Some(reservation) = PictureBudget::shared().reserve(PREPARED_BYTES_LIMIT) {
                drop(reservation);
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "closed picture retained its reservation"
            );
            common::spin_for(0.01);
        }
        set_reduce_motion_for_test(None);
    }

    pub fn empty_picture_does_not_request_repeated_redraws() {
        use tessera_ui::toolkit::component::{NodeKind, TreeNode};
        use tessera_ui::toolkit::factory::{Position, ResolvedNode};
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::toolkit::layout::container_hints;

        let view = preview_view();
        let tree = TreeNode::new(
            NodeId::root(Surface::Preferences).child("empty-preview"),
            NodeKind::Preview,
        );
        let node = ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Container(container_hints(&tree, false, &DRAWN)),
            &tessera_i18n::Localizer::with_locale("en"),
            std::rc::Rc::new(DRAWN),
        );
        show_picture(&view, &node);
        assert!(view.image().is_none());
        NSView::setNeedsDisplay(&view, false);
        show_picture(&view, &node);
        assert!(
            !view.needsDisplay(),
            "an unchanged empty picture requested another redraw"
        );
        assert!(
            !tessera_ui_macos::preferences::pictures::picture_timer_is_scheduled_for_native_test(
                &view
            )
        );
    }

    pub fn playback_ticks_stop_for_still_and_reduced_motion() {
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };
        use tracing::{
            Event, Subscriber,
            field::{Field, Visit},
        };
        use tracing_subscriber::{
            Layer,
            layer::{Context, SubscriberExt},
        };

        struct Counter(Arc<AtomicUsize>);
        struct Message(bool);
        impl Visit for Message {
            fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
                if field.name() == "message" && format!("{value:?}") == "picture playback tick" {
                    self.0 = true;
                }
            }
        }
        impl<S: Subscriber> Layer<S> for Counter {
            fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
                if event.metadata().target() == "tessera_ui::artwork_playback" {
                    let mut message = Message(false);
                    event.record(&mut message);
                    if message.0 {
                        self.0.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }
        let count = Arc::new(AtomicUsize::new(0));
        let subscriber = tracing_subscriber::registry().with(Counter(count.clone()));
        let _subscriber = tracing::subscriber::set_default(subscriber);
        set_reduce_motion_for_test(Some(false));
        let view = preview_view();
        show(&view, FRAME);
        let before = count.load(Ordering::Relaxed);
        common::spin_for(0.3);
        assert!(
            count.load(Ordering::Relaxed) > before,
            "playing picture emitted no ticks"
        );
        show(&view, THUMBNAIL);
        let settled = count.load(Ordering::Relaxed);
        common::spin_for(0.3);
        assert_eq!(
            count.load(Ordering::Relaxed),
            settled,
            "settled picture kept ticking"
        );
        set_reduce_motion_for_test(Some(true));
        show(&view, FRAME);
        let reduced = count.load(Ordering::Relaxed);
        common::spin_for(0.3);
        assert_eq!(
            count.load(Ordering::Relaxed),
            reduced,
            "reduced-motion picture kept ticking"
        );
        set_reduce_motion_for_test(None);
    }

    pub fn main() {
        let cases: [(&str, fn()); 16 + 3 * cfg!(debug_assertions) as usize] = [
            (
                "removing_a_hidden_picture_clears_its_image",
                removing_a_hidden_picture_clears_its_image,
            ),
            (
                "a_motion_notification_selects_the_final_still",
                a_motion_notification_selects_the_final_still,
            ),
            (
                "a_never_attached_view_does_not_prepare",
                a_never_attached_view_does_not_prepare,
            ),
            #[cfg(debug_assertions)]
            (
                "occlusion_transition_stops_and_restarts_picture_timer",
                occlusion_transition_stops_and_restarts_picture_timer,
            ),
            (
                "ordering_window_out_stops_timer_and_showing_it_restarts",
                ordering_window_out_stops_timer_and_showing_it_restarts,
            ),
            #[cfg(debug_assertions)]
            (
                "the_first_draw_takes_a_picture_that_is_ready",
                the_first_draw_takes_a_picture_that_is_ready,
            ),
            #[cfg(debug_assertions)]
            (
                "replacing_a_running_picture_discards_its_result",
                replacing_a_running_picture_discards_its_result,
            ),
            (
                "a_hidden_view_does_not_schedule_a_timer",
                a_hidden_view_does_not_schedule_a_timer,
            ),
            (
                "a_reshown_view_prepares_its_frame",
                a_reshown_view_prepares_its_frame,
            ),
            (
                "a_hidden_view_does_not_receive_a_frame",
                a_hidden_view_does_not_receive_a_frame,
            ),
            (
                "prepared_preview_matches_the_neutral_frame",
                prepared_preview_matches_the_neutral_frame,
            ),
            (
                "an_oversized_preview_does_not_allocate_a_frame",
                an_oversized_preview_does_not_allocate_a_frame,
            ),
            (
                "replacing_an_animation_with_a_still_picture_stops_the_old_timer",
                replacing_an_animation_with_a_still_picture_stops_the_old_timer,
            ),
            (
                "the_preview_view_changes_over_time_under_the_clock",
                the_preview_view_changes_over_time_under_the_clock,
            ),
            (
                "the_thumbnail_stays_still_under_the_clock",
                the_thumbnail_stays_still_under_the_clock,
            ),
            (
                "the_preview_view_stays_still_under_reduce_motion",
                the_preview_view_stays_still_under_reduce_motion,
            ),
            (
                "the_preview_view_stops_when_it_leaves_its_window",
                the_preview_view_stops_when_it_leaves_its_window,
            ),
            (
                "the_preview_view_stops_when_it_leaves_its_window_before_a_tick",
                the_preview_view_stops_when_it_leaves_its_window_before_a_tick,
            ),
            (
                "the_badge_pill_ends_at_the_corner_the_plan_declares",
                the_badge_pill_ends_at_the_corner_the_plan_declares,
            ),
        ];
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        // Cases that order a window front.
        const SHOWN: &[&str] = &[
            "ordering_window_out_stops_timer_and_showing_it_restarts",
            "the_preview_view_stops_when_it_leaves_its_window",
            "the_preview_view_stops_when_it_leaves_its_window_before_a_tick",
        ];
        let mut failed = Vec::new();
        for (name, case) in cases {
            let passed = if SHOWN.contains(&name) {
                common::run_shown_case(mtm, name, case)
            } else {
                common::run_case(mtm, name, case)
            };
            if !passed {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "failed tests: {failed:?}");
    }
}

#[cfg(target_os = "macos")]
pub use native::empty_picture_does_not_request_repeated_redraws;
#[cfg(target_os = "macos")]
pub use native::playback_ticks_stop_for_still_and_reduced_motion;
#[cfg(all(target_os = "macos", debug_assertions))]
pub use native::{
    a_new_size_or_scale_prepares_another_picture,
    closing_during_preparation_returns_the_reservation,
    the_first_draw_is_not_empty_during_the_font_scan,
    visible_frame_does_not_block_a_full_budget_replacement,
};

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
