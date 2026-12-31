// SPDX-License-Identifier: GPL-3.0-or-later
//! The first frame of a picture is drawn for the size the page keeps, and only a real change of
//! width gives it another one.
//!
//! No case orders a window in. The pictures of a page in no window prepare real frames, with
//! their visibility forced. The cases that build the window prepare none, so the speed of the
//! worker has no part in their result.
//! `harness = false`: the views only exist on the process main thread.

use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSImageView, NSView, NSWindow};
use objc2_foundation::NSSize;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::layouts::{gallery_id, page_id};
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_macos::preferences::permission::content_id;
use tessera_ui_macos::preferences::pictures::picture_sizes_told_for_native_test as told;
use tessera_ui_macos::preferences::pictures::set_picture_visibility_for_native_test as see;
use tessera_ui_macos::{
    MacHarness, PageForTest, page_for_test, set_reduce_motion_for_test, take_page_refits_for_test,
};

use crate::common::{finish, run_case, spin_for, wait_for_pictures, walk};

type Points = (f64, f64);

const WIDE: f64 = 890.0;
const NARROW: f64 = 720.0;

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

/// Each page, the large pictures it shows at least and their aspect.
fn pages() -> [(SectionId, usize, f64); 2] {
    let drawn = model().drawn;
    let area = drawn.preview.area;
    [
        // The thumbnail of each monitor.
        (SectionId::Session, 2, drawn.areas.thumbnail_aspect),
        // The picture of the layout shown beside the cycle.
        (
            SectionId::Layouts,
            1,
            f64::from(area.height()) / f64::from(area.width()),
        ),
    ]
}

/// The picture views under `view`, in view order.
fn views(view: &NSView) -> Vec<Retained<NSImageView>> {
    let mut found = Vec::new();
    walk(view, &mut |view| {
        if view.class().name().to_bytes() == b"TesseraPictureView"
            && !view.isHiddenOrHasHiddenAncestor()
            && let Ok(picture) = view.retain().downcast::<NSImageView>()
        {
            found.push(picture);
        }
    });
    found
}

/// The views that have a player. An icon or a symbol is the same kind of view with an image of its
/// own: its player is told nothing.
fn pictures(view: &NSView) -> Vec<Retained<NSImageView>> {
    let mut found = views(view);
    found.retain(|picture| !told(picture).is_empty());
    found
}

/// The size `picture` was last told, in points.
fn size_told(picture: &NSImageView) -> Points {
    *told(picture).last().expect("a picture with a player")
}

/// The size the frame on show was drawn for.
fn shown(picture: &NSImageView) -> Option<Points> {
    picture.image().map(|image| {
        let size = image.size();
        (size.width, size.height)
    })
}

/// The page declares at least `least` pictures of `aspect` wider than any capped one: a check that
/// found none would pass for nothing.
fn assert_large(section: SectionId, sizes: &[Points], (least, aspect): (usize, f64)) {
    let capped = f64::from(model().drawn.preview.area.width());
    let large = sizes
        .iter()
        .filter(|(width, height)| *width > capped && (height - width * aspect).abs() < 1.0)
        .count();
    assert!(
        large >= least,
        "{section:?}: {large} large pictures of the {least} it declares: {sizes:?}"
    );
}

fn lay_out(page: &mut PageForTest, width: f64) {
    page.view.setFrameSize(NSSize::new(width, 700.0));
    page.view.layoutSubtreeIfNeeded();
    page.fit();
    page.view.layoutSubtreeIfNeeded();
}

/// Lets the pictures of a page in no window prepare their frames, and waits for the worker.
fn show_pictures(page: &PageForTest) {
    for picture in pictures(&page.view) {
        see(&picture, true, true);
    }
    wait_for_pictures(&page.view);
}

/// The program with no Dock tile, its pictures still.
fn start() -> MainThreadMarker {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    set_reduce_motion_for_test(Some(true));
    mtm
}

fn each_page(name: &str, check: impl Fn(MainThreadMarker, SectionId, (usize, f64))) {
    let mtm = start();
    let results = pages().map(|(section, least, aspect)| {
        run_case(mtm, &format!("{name} {section:?}"), || {
            check(mtm, section, (least, aspect));
        })
    });
    finish(&results);
}

fn assert_nothing_shown(mtm: MainThreadMarker) {
    assert!(
        NSApplication::sharedApplication(mtm)
            .windows()
            .iter()
            .all(|window| !window.isVisible()),
        "a window was ordered in"
    );
}

/// The layout comes first: the first frame of every picture is drawn for the size it keeps.
pub fn a_picture_laid_out_first_shows_its_size() {
    each_page(
        "a_picture_laid_out_first_shows_its_size",
        |mtm, section, large| {
            let mut page = page_for_test(model(), section, false, mtm);
            lay_out(&mut page, WIDE);
            let found = pictures(&page.view);
            let sizes: Vec<_> = found.iter().map(|picture| size_told(picture)).collect();
            assert_large(section, &sizes, large);
            assert!(
                found.iter().all(|picture| shown(picture).is_none()),
                "{section:?}: a picture nobody can see has a frame"
            );
            show_pictures(&page);
            for (picture, size) in found.iter().zip(&sizes) {
                assert_eq!(shown(picture), Some(*size), "{section:?}: first frame");
                assert_eq!(size_told(picture), *size, "{section:?}: told another size");
            }
            assert_nothing_shown(mtm);
        },
    );
}

/// The room of a settled page changes: each thumbnail of the Areas page is told one more size and
/// shows one more frame, drawn for it.
pub fn a_real_change_of_width_shows_another_frame() {
    let mtm = start();
    let (section, least, aspect) = pages()[0];
    let result = run_case(mtm, "a_real_change_of_width_shows_another_frame", || {
        let mut page = page_for_test(model(), section, false, mtm);
        lay_out(&mut page, WIDE);
        show_pictures(&page);
        let before: Vec<_> = pictures(&page.view)
            .into_iter()
            .map(|picture| (told(&picture), picture.image(), picture))
            .collect();
        page.view.setFrameSize(NSSize::new(NARROW, 700.0));
        page.view.layoutSubtreeIfNeeded();
        wait_for_pictures(&page.view);
        let mut changed = Vec::new();
        for (heard, image, picture) in &before {
            let all = told(picture);
            assert_eq!(shown(picture), all.last().copied(), "the frame on show");
            if all.last() != heard.last() {
                assert_eq!(all.len(), heard.len() + 1, "told {heard:?}, then {all:?}");
                assert!(
                    picture.image() != *image,
                    "the frame of before is still there"
                );
                changed.push(size_told(picture));
            }
        }
        assert_large(section, &changed, (least, aspect));
        assert_nothing_shown(mtm);
    });
    finish(&[result]);
}

/// Lays the window out as AppKit does, before and after the fit that a new width asks for.
fn settle(content: &NSView) {
    content.layoutSubtreeIfNeeded();
    spin_for(0.05);
    content.layoutSubtreeIfNeeded();
}

fn content(window: &NSWindow) -> Retained<NSView> {
    window.contentView().expect("the window has content")
}

/// The window with a page other than `section` open.
fn opened(section: SectionId) -> (MacHarness, Retained<NSWindow>) {
    // A failed page closes its window, and the program drops a window that is not open a moment
    // later: that must not be the one built here.
    spin_for(0.2);
    let harness =
        MacHarness::build_offscreen(Rc::new(model), WindowSpec::PREFERENCES.width(), section);
    let window = harness.window().expect("the window is built");
    harness.post(WindowInput::SectionPicked(SectionId::Mouse));
    settle(&content(&window));
    (harness, window)
}

/// After `act`, every picture of the page stands at the size it keeps before the run loop turns
/// again: from that turn on a frame can be shown, and AppKit lays the window out only later.
fn stands_at_once(
    window: &NSWindow,
    (section, large): (SectionId, (usize, f64)),
    act: impl FnOnce(),
) {
    take_page_refits_for_test();
    act();
    let at_once: Vec<_> = views(&content(window))
        .into_iter()
        .map(|picture| (told(&picture), picture))
        .collect();
    settle(&content(window));
    let refits = take_page_refits_for_test();
    let kept = pictures(&content(window));
    assert!(
        kept.iter()
            .all(|picture| at_once.iter().any(|(_, seen)| seen == picture)),
        "{section:?}: a picture was built again"
    );
    let sizes: Vec<_> = kept.iter().map(|picture| size_told(picture)).collect();
    assert_large(section, &sizes, large);
    let provisional: Vec<_> = at_once
        .iter()
        .map(|(heard, picture)| (heard, told(picture)))
        .filter(|(heard, all)| *heard != all)
        .collect();
    println!("{section:?}: refits {refits:?}, provisional {provisional:?}");
    assert!(
        provisional.is_empty(),
        "{section:?}: a frame could be shown at a size the page does not keep \
         (told at once, told in all): {provisional:?}, refits {refits:?}"
    );
}

/// A page opened from another.
pub fn run() {
    each_page("page_mounts_at_its_width", |mtm, section, large| {
        let (harness, window) = opened(section);
        stands_at_once(&window, (section, large), || {
            harness.post(WindowInput::SectionPicked(section));
        });
        assert_eq!(harness.section(), Some(section), "the page was not opened");
        assert_nothing_shown(mtm);
    });
}

/// The Layouts page on show gets the picture of another layout.
pub fn another_layout_shows_its_picture_at_its_width() {
    let mtm = start();
    let name = "another_layout_shows_its_picture_at_its_width";
    let (section, least, aspect) = pages()[1];
    let sizes = |found: &[Retained<NSImageView>]| -> Vec<Points> {
        found.iter().map(|picture| size_told(picture)).collect()
    };
    let result = run_case(mtm, name, || {
        let (harness, window) = opened(section);
        harness.post(WindowInput::SectionPicked(section));
        settle(&content(&window));
        let before = pictures(&content(&window));
        let other = LayoutId::DEFAULT_CYCLE
            .into_iter()
            .find(|layout| *layout != model().selected_layout)
            .expect("a cycle of more than one layout");
        let row = gallery_id(&page_id(&content_id())).keyed("card", other.key());
        stands_at_once(&window, (section, (least, aspect)), || {
            harness.post(WindowInput::Edit(row, Edit::Press));
        });
        let now = pictures(&content(&window));
        let (stayed, gone): (Vec<_>, Vec<_>) = before
            .into_iter()
            .partition(|picture| now.contains(picture));
        // A page mounted again would keep none of its pictures.
        assert!(!stayed.is_empty(), "the page was not rendered in place");
        assert_large(section, &sizes(&gone), (least, aspect));
        let (_, built): (Vec<_>, Vec<_>) = now
            .into_iter()
            .partition(|picture| stayed.contains(picture));
        assert_large(section, &sizes(&built), (least, aspect));
        assert_nothing_shown(mtm);
    });
    finish(&[result]);
}
