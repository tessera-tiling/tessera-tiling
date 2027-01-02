// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of a page arrive after the page is laid out, and nothing on it moves: every text,
//! control and picture keeps its place from before the first frame until the animation runs.
//!
//! No window: the page is a view of a fixed width, and its pictures prepare real frames, with
//! their visibility forced.
//! `harness = false`: the views only exist on the process main thread.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSControl, NSImage, NSImageView, NSTextField,
    NSView,
};
use objc2_core_foundation::CGRect;
use objc2_foundation::NSSize;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_macos::preferences::pictures::picture_sizes_told_for_native_test as told;
use tessera_ui_macos::preferences::pictures::picture_timer_is_scheduled_for_native_test as waits;
use tessera_ui_macos::preferences::pictures::set_picture_visibility_for_native_test as see;
use tessera_ui_macos::{PageForTest, page_for_test, set_reduce_motion_for_test};

use crate::common::{finish, run_case, shown_windows, wait_until, walk};

/// The widths of the page, in points: with room, and narrow.
const WIDTHS: [f64; 2] = [890.0, 720.0];
/// The difference between two places that is no move, in points.
const SAME: f64 = 0.01;

/// Where a view of the page stands.
struct Place {
    view: Retained<NSView>,
    rect: CGRect,
    hidden: bool,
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

/// The place of every view under `page`, in view order. What AppKit keeps inside a picture view to
/// draw its image is not a part of the page.
fn places(page: &NSView) -> Vec<Place> {
    fn visit(view: &NSView, page: &NSView, found: &mut Vec<Place>) {
        found.push(Place {
            view: view.retain(),
            rect: view.convertRect_toView(view.bounds(), Some(page)),
            hidden: view.isHiddenOrHasHiddenAncestor(),
        });
        if view.class().name().to_bytes() != b"TesseraPictureView" {
            for child in view.subviews() {
                visit(&child, page, found);
            }
        }
    }
    let mut found = Vec::new();
    visit(page, page, &mut found);
    found
}

/// The views that have a player and can be seen. An icon or a symbol is the same kind of view with
/// an image of its own: its player is told nothing.
fn pictures(page: &NSView) -> Vec<Retained<NSImageView>> {
    let mut found = Vec::new();
    walk(page, &mut |view| {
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

/// The class of `view`, and the words of a text.
fn name(view: &NSView) -> String {
    let class = view.class().name().to_string_lossy().into_owned();
    match view.downcast_ref::<NSTextField>() {
        Some(text) => format!("{class} {:?}", text.stringValue().to_string()),
        None => class,
    }
}

fn differ(one: CGRect, other: CGRect) -> bool {
    [
        one.origin.x - other.origin.x,
        one.origin.y - other.origin.y,
        one.size.width - other.size.width,
        one.size.height - other.size.height,
    ]
    .iter()
    .any(|by| by.abs() > SAME)
}

/// Nothing on `page` left the place it had in `before`.
fn assert_still(page: &NSView, before: &[Place], when: &str) {
    let now = places(page);
    assert!(
        before.len() == now.len()
            && before
                .iter()
                .zip(&now)
                .all(|(held, place)| held.view == place.view),
        "{when}: the page has other views, {} then {}",
        before.len(),
        now.len()
    );
    let moved: Vec<_> = before
        .iter()
        .zip(&now)
        .filter(|(held, place)| held.hidden != place.hidden || differ(held.rect, place.rect))
        .map(|(held, place)| {
            format!(
                "{}: {:?} hidden {} then {:?} hidden {}",
                name(&held.view),
                held.rect,
                held.hidden,
                place.rect,
                place.hidden
            )
        })
        .collect();
    assert!(
        moved.is_empty(),
        "{when}: {} of {} views moved:\n{}",
        moved.len(),
        now.len(),
        moved.join("\n")
    );
}

/// Lays every view of the page out again, also those that asked for no layout.
fn lay_out_again(page: &mut PageForTest) {
    walk(&page.view, &mut |view| view.setNeedsLayout(true));
    page.view.layoutSubtreeIfNeeded();
    page.fit();
    page.view.layoutSubtreeIfNeeded();
}

fn stands_still(mtm: MainThreadMarker, section: SectionId, least: usize, width: f64) {
    let mut page = page_for_test(model(), section, false, mtm);
    page.view.setFrameSize(NSSize::new(width, 700.0));
    // Twice: the first fit can fold a table, and the views it makes get their places in the next.
    lay_out_again(&mut page);
    lay_out_again(&mut page);
    let before = places(&page.view);
    let found = pictures(&page.view);
    assert!(
        found.len() >= least && found.iter().all(|picture| picture.image().is_none()),
        "{section:?}: {} pictures of at least {least}, all empty",
        found.len()
    );
    let texts = before
        .iter()
        .filter(|place| !place.hidden && place.view.downcast_ref::<NSTextField>().is_some())
        .count();
    let controls = before
        .iter()
        .filter(|place| {
            !place.hidden
                && place.view.downcast_ref::<NSControl>().is_some()
                && place.view.downcast_ref::<NSTextField>().is_none()
                && place.view.downcast_ref::<NSImageView>().is_none()
        })
        .count();
    println!(
        "{section:?} at {width}: {} views, {} pictures, {texts} texts, {controls} controls",
        before.len(),
        found.len()
    );
    assert!(
        texts > 0 && controls > 0,
        "{section:?}: nothing beside the pictures"
    );
    // A page that moves without a picture would blame the pictures for it.
    lay_out_again(&mut page);
    assert_still(&page.view, &before, "another layout, no picture yet");

    for picture in &found {
        see(picture, true, true);
    }
    let mut firsts: Vec<Option<Retained<NSImage>>> = vec![None; found.len()];
    wait_until("a picture did not get its frames", || {
        page.view.layoutSubtreeIfNeeded();
        assert_still(&page.view, &before, "while the frames arrive");
        // A picture is through with its start when it shows another frame than its first one, or
        // when it shows one and asks for no other.
        found
            .iter()
            .zip(&mut firsts)
            .fold(true, |all, (picture, first)| {
                let image = picture.image();
                if first.is_none() {
                    first.clone_from(&image);
                }
                all && image.is_some() && (image != *first || !waits(picture))
            })
    });
    lay_out_again(&mut page);
    assert_still(&page.view, &before, "another layout, with the pictures");
    assert!(
        shown_windows(mtm).is_empty(),
        "{section:?}: a window was ordered in"
    );
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    set_reduce_motion_for_test(Some(false));
    let mut results = Vec::new();
    // A thumbnail for each monitor, and the picture of the layout shown beside the cycle.
    for (section, least) in [(SectionId::Session, 2), (SectionId::Layouts, 1)] {
        for width in WIDTHS {
            results.push(run_case(
                mtm,
                &format!("the_page_stands_still_when_its_pictures_arrive {section:?} {width}"),
                || stands_still(mtm, section, least, width),
            ));
        }
    }
    set_reduce_motion_for_test(None);
    finish(&results);
}
