// SPDX-License-Identifier: GPL-3.0-or-later
//! A picture of a page opened from another keeps its place from its first frame on: once it is
//! drawn, no later layout gives it another width, height or origin.
//!
//! The window is transparent, off every screen, takes no click and never becomes the key one. It
//! is a diagnosis: a visible window can differ in occlusion, scale and timing.
//! `harness = false`: the views only exist on the process main thread.

#[cfg(all(target_os = "macos", debug_assertions))]
mod native {
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{NSImageView, NSWindow};
    use objc2_core_foundation::CGRect;
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui_macos::preferences::pictures::picture_sizes_told_for_native_test as told;
    use tessera_ui_macos::preferences::pictures::set_picture_visibility_for_native_test as see;
    use tessera_ui_macos::take_page_refits_for_test;

    use crate::common::{close_all, finish, open_unseen, run_case, spin_for, walk, window_over};

    /// How long the first frames of a page may take.
    const FIRST_FRAMES: Duration = Duration::from_secs(10);
    /// How long nothing may move for the page to count as settled.
    const STILL: Duration = Duration::from_millis(500);

    /// A picture at its first frame.
    struct First {
        picture: Retained<NSImageView>,
        place: CGRect,
        /// The size the frame was drawn for: a layout can come between the frame and this look.
        drawn: (f64, f64),
        told: Vec<(f64, f64)>,
        refits: usize,
    }

    fn model() -> PreferencesModel {
        let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
        model.monitors = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
        model.monitor_move_targets = model.monitors.clone();
        model.monitor_sizes = [(1, (2560, 1440)), (2, (2560, 1440))].into();
        model.focused_output = Some(1);
        model
            .general
            .unavailable
            .insert("workspaces.assignments".to_owned(), "monitors".to_owned());
        model
    }

    /// The pictures of the window that have a player, in view order. An icon or a symbol is the
    /// same kind of view with an image of its own: its player is told nothing.
    fn pictures(window: &NSWindow) -> Vec<Retained<NSImageView>> {
        let mut found = Vec::new();
        let content = window.contentView().expect("the window has content");
        walk(&content, &mut |view| {
            if view.class().name().to_bytes() == b"TesseraPictureView"
                && !view.isHiddenOrHasHiddenAncestor()
                && let Ok(picture) = view.retain().downcast::<NSImageView>()
                && !told(&picture).is_empty()
            {
                found.push(picture);
            }
        });
        found
    }

    /// Where `picture` stands in its window.
    fn place(picture: &NSImageView) -> CGRect {
        picture.convertRect_toView(picture.bounds(), None)
    }

    /// Opens `section`, notes each picture at its first frame, lets the page settle and compares.
    /// The page must show at least `least` large pictures of `aspect`: wider than any capped one.
    fn keeps_its_place(
        window: &NSWindow,
        open: impl FnOnce(),
        (section, least, aspect): (SectionId, usize, f64),
    ) {
        take_page_refits_for_test();
        let opened = Instant::now();
        open();
        let mut refits = Vec::new();
        let mut first: Vec<First> = Vec::new();
        let (mut still, mut last) = (Instant::now(), Vec::new());
        loop {
            // A window off the screen counts as covered: its pictures would wait to be seen.
            for picture in pictures(window) {
                see(&picture, false, true);
            }
            spin_for(0.005);
            let shown = pictures(window);
            refits.extend(take_page_refits_for_test());
            for picture in &shown {
                let Some(image) = picture.image() else {
                    continue;
                };
                if first.iter().any(|seen| seen.picture == *picture) {
                    continue;
                }
                let drawn = image.size();
                let seen = First {
                    picture: picture.clone(),
                    place: place(picture),
                    drawn: (drawn.width, drawn.height),
                    told: told(picture),
                    refits: refits.len(),
                };
                println!(
                    "{section:?} +{} ms first frame: {:?}, drawn for {:?}, told {:?}, \
                     refits {refits:?}",
                    opened.elapsed().as_millis(),
                    seen.place,
                    seen.drawn,
                    seen.told
                );
                first.push(seen);
            }
            let now: Vec<_> = shown.iter().map(|picture| place(picture)).collect();
            if now != last {
                println!(
                    "{section:?} +{} ms places: {now:?}",
                    opened.elapsed().as_millis()
                );
                (still, last) = (Instant::now(), now);
            }
            let drawn = !shown.is_empty() && shown.iter().all(|picture| picture.image().is_some());
            if drawn && still.elapsed() >= STILL {
                break;
            }
            assert!(
                opened.elapsed() < FIRST_FRAMES,
                "{section:?}: {} first frames for {} pictures in time, refits {refits:?}",
                first.len(),
                shown.len()
            );
        }
        println!("{section:?} settled, refits {refits:?}");

        let held = pictures(window);
        assert!(
            held.len() == first.len() && first.iter().all(|seen| held.contains(&seen.picture)),
            "{section:?}: built again after a first frame: {} pictures now, {} drew one",
            held.len(),
            first.len()
        );
        let capped = f64::from(model().drawn.preview.area.width());
        let sizes: Vec<_> = held.iter().map(|picture| told(picture)).collect();
        let large = sizes
            .iter()
            .filter_map(|told| told.last())
            .filter(|(width, height)| *width > capped && (height - width * aspect).abs() < 1.0)
            .count();
        assert!(
            large >= least,
            "{section:?}: {large} large pictures of the {least} it declares, told {sizes:?}"
        );
        for seen in &first {
            let (now, all) = (place(&seen.picture), told(&seen.picture));
            assert_eq!(
                seen.place, now,
                "{section:?}: moved after its first frame, told {all:?}; {} of the refits \
                 {refits:?} came before it",
                seen.refits
            );
            assert_eq!(
                seen.told, all,
                "{section:?}: told a size after its first frame"
            );
            assert_eq!(
                Some(&seen.drawn),
                all.last(),
                "{section:?}: its first frame was drawn for another size, told {all:?}"
            );
        }
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let drawn = model().drawn;
        let area = drawn.preview.area;
        let sample = f64::from(area.height()) / f64::from(area.width());
        // Each section has its own window: a fault in one leaves the other its run.
        let results = [
            // The thumbnail of each monitor.
            (SectionId::Session, 2, drawn.areas.thumbnail_aspect),
            // The picture of the layout shown beside the cycle.
            (SectionId::Layouts, 1, sample),
        ]
        .map(|page| {
            let section = page.0;
            run_case(mtm, &format!("page_opens_at_its_width {section:?}"), || {
                let (adapter, window) =
                    window_over(Rc::new(model), Rc::new(|_| Ok(())), SectionId::Mouse, mtm);
                spin_for(0.2);
                // Opening a page brings its window to the front: unseen, it takes neither the
                // keys nor the focus of the person at this Mac.
                keeps_its_place(&window, || open_unseen(&adapter, section), page);
                close_all(mtm);
            })
        });
        finish(&results);
    }
}

#[cfg(all(target_os = "macos", debug_assertions))]
pub fn run() {
    native::main();
}
