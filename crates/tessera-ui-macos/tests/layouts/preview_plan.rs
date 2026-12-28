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
        tessera_ui_macos::preferences::pictures::picture_view_for_native_test(mtm)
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
            .zip(expected.rgba.chunks_exact(4))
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
        let seen = shown_over(&view, 12);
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
        let seen = shown_over(&view, 12);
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
        let seen = shown_over(&view, 8);
        set_reduce_motion_for_test(None);
        assert!(
            seen.iter().all(|picture| *picture == settled),
            "the picture moved under Reduce Motion"
        );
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
        // SAFETY: a plain titled window on the main thread, never shown.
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
        if before_a_tick {
            show_raw(&view, FRAME);
            view.removeFromSuperview();
            common::spin_for(0.3);
            set_reduce_motion_for_test(None);
            assert!(view.image().is_none(), "a hidden view received a frame");
            return;
        }
        show(&view, FRAME);
        common::spin_for(0.15);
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

    pub fn main() {
        let cases: [(&str, fn()); 12 + cfg!(debug_assertions) as usize] = [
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
        let mut failed = Vec::new();
        for (name, case) in cases {
            if !common::run_case(mtm, name, case) {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "failed tests: {failed:?}");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
