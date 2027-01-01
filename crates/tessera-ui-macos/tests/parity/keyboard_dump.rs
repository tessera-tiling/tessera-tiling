// SPDX-License-Identifier: GPL-3.0-or-later
//! Each page of Preferences with the keyboard and without it, compared view by view in the dump
//! that the parity gate reads. The window takes the front of the Mac, so the case needs a desktop
//! nobody works on; it is `UNRUN` when macOS keeps another program in front.
//!
//! What may differ is written here, before any run: the colour columns, and only on
//! - the focused control,
//! - the selected row of the list of pages,
//! - the title bar,
//! - the controls that AppKit paints grey in a window without the keyboard: switch, check box,
//!   slider, default button and pop-up.
//!
//! Text, size, place, order and presence never differ. The dump has no column for the focus ring:
//! `list_row_focus_ring` and `focus_ring_contrast` measure it. That a page with the keyboard has
//! the values of the core is the subject of `appkit_provider_core_values`.

use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSButton, NSControl,
    NSEventMask, NSPopUpButton, NSSegmentedControl, NSSlider, NSSwitch, NSTableRowView,
    NSTableView, NSTextField, NSView, NSWindow,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSObjectProtocol};
use tessera_backend_test_support::live_session::exit_unrun;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SECTIONS;
use tessera_ui_test_support::assert_eq;

use crate::common::{mac_model, other_key_window, settle, window_over};
use crate::dump;

const CASE: &str = "appkit_page_with_and_without_the_keyboard";
/// The `foreground` and `fill` columns of the dump.
const COLOURS: [usize; 2] = [11, 12];

/// Whether AppKit may paint `view` in other colours when the window has no keyboard.
fn follows_the_keyboard(view: &NSView, focused: Option<&NSView>) -> bool {
    let check_box = || {
        view.accessibilityRole()
            .is_some_and(|role| role.to_string() == "AXCheckBox")
    };
    view.downcast_ref::<NSSwitch>().is_some()
        || view.downcast_ref::<NSSlider>().is_some()
        || view.downcast_ref::<NSPopUpButton>().is_some()
        || view
            .downcast_ref::<NSButton>()
            .is_some_and(|button| button.keyEquivalent().to_string() == "\r" || check_box())
        || view
            .downcast_ref::<NSTableRowView>()
            .is_some_and(NSTableRowView::isSelected)
        || focused.is_some_and(|focused| std::ptr::eq(focused, view))
}

/// One flag per row that [`dump::walk`] writes for `view`, in its order.
fn flags(view: &NSView, focused: Option<&NSView>, inside: bool, out: &mut Vec<bool>) {
    if view.isHidden() {
        return;
    }
    let may = inside || follows_the_keyboard(view, focused);
    out.push(may);
    if let Some(control) = view.downcast_ref::<NSSegmentedControl>()
        && control.respondsToSelector(sel!(tesseraCellAt:))
    {
        out.extend((0..control.segmentCount()).map(|_| may));
    }
    for child in view.subviews().iter() {
        flags(&child, focused, may, out);
    }
}

type Row = (Vec<String>, bool);

fn rows(window: &NSWindow) -> Vec<Row> {
    settle(window);
    let content = window.contentView().expect("the window has content");
    let focused = window
        .firstResponder()
        .and_then(|responder| responder.downcast::<NSView>().ok());
    let mut text = String::new();
    let mut may = Vec::new();
    dump::walk(&content, &content, 0, &mut text);
    flags(&content, focused.as_deref(), false, &mut may);
    for accessory in window.titlebarAccessoryViewControllers() {
        let view = accessory.view();
        dump::walk(&view, &content, 1, &mut text);
        flags(&view, focused.as_deref(), true, &mut may);
    }
    let rows: Vec<Vec<String>> = text
        .lines()
        .map(|line| line.split('\t').map(str::to_owned).collect())
        .collect();
    assert_eq!(rows.len(), may.len(), "a row of the dump has no view");
    rows.into_iter().zip(may).collect()
}

/// The program is in front and `window` has the keyboard.
fn bring_forward(app: &NSApplication, window: &NSWindow) {
    window.setAlphaValue(1.0);
    window.makeKeyAndOrderFront(None);
    // The runner of the cases only counts the requests to come forward.
    tessera_ui_platform_macos::runloop::set_activation_tap(None);
    tessera_ui_platform_macos::runloop::activate();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !(app.isActive() && window.isKeyWindow()) {
        if Instant::now() > deadline {
            exit_unrun(CASE, "front window", "macOS kept another program in front");
        }
        // SAFETY: AppKit owns the static run-loop mode name.
        let mode = unsafe { NSDefaultRunLoopMode };
        if let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&NSDate::dateWithTimeIntervalSinceNow(0.05)),
            mode,
            true,
        ) {
            app.sendEvent(&event);
        }
    }
}

/// The first control of the page that takes the focus. A text box is left out: AppKit adds the
/// view of its editor.
fn focus_a_control(window: &NSWindow) {
    let mut controls = Vec::<Retained<NSControl>>::new();
    let content = window.contentView().expect("the window has content");
    crate::common::collect(&content, &mut controls);
    let taken = controls
        .iter()
        .filter(|control| {
            control.isEnabled()
                && !control.isHiddenOrHasHiddenAncestor()
                && control.downcast_ref::<NSTextField>().is_none()
                && control.downcast_ref::<NSTableView>().is_none()
        })
        .any(|control| window.makeFirstResponder(Some(control)));
    assert!(taken, "no control of the page takes the focus");
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    let app = NSApplication::sharedApplication(mtm);
    let regular = NSApplicationActivationPolicy::Regular;
    assert!(
        app.setActivationPolicy(regular),
        "AppKit refused {regular:?}"
    );
    tessera_ui_macos::set_shown_window_policy(regular);
    let mut wrong = Vec::new();
    for section in SECTIONS.iter().map(|section| section.id) {
        let (_adapter, window) = window_over(
            Rc::new(|| mac_model(&Localizer::with_locale("en"))),
            Rc::new(|_| Ok(())),
            section,
            mtm,
        );
        bring_forward(&app, &window);
        focus_a_control(&window);
        let with = rows(&window);

        let other = other_key_window(mtm);
        assert!(!window.isKeyWindow(), "the page kept the keyboard");
        let without = rows(&window);
        other.close();
        window.close();

        let shown = |rows: &[Row]| rows.iter().map(|row| row.0[1].clone()).collect::<Vec<_>>();
        assert_eq!(
            shown(&with),
            shown(&without),
            "{section:?}: the page has other views"
        );
        for ((with, may), (without, _)) in with.iter().zip(&without) {
            for (column, (a, b)) in with.iter().zip(without).enumerate() {
                if a != b && !(*may && COLOURS.contains(&column)) {
                    wrong.push(format!(
                        "{section:?}: column {column} of {} {:?} is {a} with the keyboard, {b} without",
                        with[1], with[9]
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
