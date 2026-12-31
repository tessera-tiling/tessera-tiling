// SPDX-License-Identifier: GPL-3.0-or-later
//! The text that the pages of the real window cut, in every shipped language and at both swept
//! widths. The program with the contributed pages includes this file too, so both read the text the
//! same way. No window is ordered in.
#![allow(dead_code, unsafe_code)]

use std::rc::Rc;
use std::sync::Arc;

use objc2::rc::{Retained, autoreleasepool};
use objc2::{MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::{
    NSBezelStyle, NSButton, NSClipView, NSControl, NSControlStateValueOff, NSLayoutAttribute,
    NSLayoutRelation, NSPopUpButton, NSTableView, NSTextField, NSView, NSWindow,
};
use objc2_foundation::{NSDate, NSPoint, NSRect, NSRunLoop, NSSize};
use tessera_i18n::Localizer;
use tessera_ui::extension::SectionContribution;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui_macos::MacHarness;
use tessera_ui_test_support::conformance::SWEPT_WIDTHS;

/// The height of the measured windows: the whole list of pages fits in it.
const HEIGHT: f64 = 800.0;

/// Whether the text of a label or button is cut: a single line wider than the view, or a
/// wrapping one taller than the view at the width it has.
pub fn text_is_cut(control: &NSControl) -> bool {
    // A pop-up shows its chosen title; the cell's size counts the longest item of its menu.
    if let (Some(popup), Some(mtm)) = (
        control.downcast_ref::<NSPopUpButton>(),
        MainThreadMarker::new(),
    ) && let Some(title) = popup.titleOfSelectedItem()
    {
        let shown = NSPopUpButton::initWithFrame_pullsDown(
            NSPopUpButton::alloc(mtm),
            NSRect::new(NSPoint::ZERO, NSSize::ZERO),
            false,
        );
        shown.addItemWithTitle(&title);
        return shown.intrinsicContentSize().width > popup.frame().size.width + 0.5;
    }
    let Some(cell) = control.cell() else {
        return false;
    };
    let frame = control.frame();
    let unbounded = NSSize::new(100_000.0, 100_000.0);
    let line = cell.cellSizeForBounds(NSRect::new(NSPoint::ZERO, unbounded));
    if cell.wraps() {
        let wrapped = cell.cellSizeForBounds(NSRect::new(
            NSPoint::ZERO,
            NSSize::new(frame.size.width, 100_000.0),
        ));
        wrapped.height > frame.size.height + 0.5 || wrapped.width > frame.size.width + 0.5
    } else {
        line.width > frame.size.width + 0.5 || line.height > frame.size.height + 0.5
    }
}

/// Whether an ancestor that clips to its bounds (a row, a stack) hides part of `view`: what
/// it may show is smaller than its own bounds. A clip view only scrolls the view out of
/// sight, so the walk up stops at the document view it scrolls.
pub fn clipped_by_ancestors(view: &NSView) -> bool {
    let bounds = view.bounds();
    let (mut left, mut bottom) = (bounds.origin.x, bounds.origin.y);
    let (mut right, mut top) = (left + bounds.size.width, bottom + bounds.size.height);
    // SAFETY: a plain getter of a view of the window, on the main thread.
    let parent = |view: &NSView| unsafe { view.superview() };
    let mut ancestor = parent(view);
    while let Some(up) = ancestor {
        if up.downcast_ref::<NSClipView>().is_some() {
            break;
        }
        if up.clipsToBounds() {
            let shown = view.convertRect_fromView(up.bounds(), Some(&up));
            left = left.max(shown.origin.x);
            bottom = bottom.max(shown.origin.y);
            right = right.min(shown.origin.x + shown.size.width);
            top = top.min(shown.origin.y + shown.size.height);
        }
        ancestor = parent(&up);
    }
    bounds.size.width - (right - left).max(0.0) > 0.5
        || bounds.size.height - (top - bottom).max(0.0) > 0.5
}

/// The shown labels, buttons and pop-ups under `view` that do not show their whole text.
pub fn cut_texts(view: &NSView) -> Vec<String> {
    let mut cut = Vec::new();
    for_each_shown(view, &mut |view| {
        let text = if let Some(field) = view.downcast_ref::<NSTextField>() {
            // A box to type in scrolls its text.
            if field.isEditable() {
                return;
            }
            field.stringValue().to_string()
        } else if let Some(popup) = view.downcast_ref::<NSPopUpButton>() {
            popup
                .titleOfSelectedItem()
                .map(|title| title.to_string())
                .unwrap_or_default()
        } else if let Some(button) = view.downcast_ref::<NSButton>() {
            button.title().to_string()
        } else {
            return;
        };
        let control = view.downcast_ref::<NSControl>().expect("a control");
        if !text.is_empty() && (text_is_cut(control) || clipped_by_ancestors(view)) {
            cut.push(format!("{text:?} is cut at {:?}", view.frame().size));
        }
    });
    cut
}

pub fn for_each_shown(view: &NSView, visit: &mut dyn FnMut(&NSView)) {
    if view.isHidden() {
        return;
    }
    visit(view);
    for child in view.subviews().iter() {
        for_each_shown(&child, visit);
    }
}

/// The window with `page` open and laid out, `width` wide, never ordered in.
pub fn open_offscreen(
    model: Rc<dyn Fn() -> PreferencesModel>,
    contributed: &[Arc<dyn SectionContribution>],
    width: u32,
    page: SectionId,
) -> (MacHarness, Retained<NSWindow>) {
    let harness = MacHarness::build_offscreen_with(model, contributed.to_vec(), width, page);
    let window = harness.window().expect("the window is built");
    widen(&window, f64::from(width));
    // The window mounts a page when another one was open before it.
    let other = if page == SectionId::About {
        SectionId::Application
    } else {
        SectionId::About
    };
    for section in [other, page] {
        harness.post(WindowInput::SectionPicked(section));
    }
    lay_out(&window);
    assert_eq!(harness.section(), Some(page), "the page was not opened");
    assert!(!window.isVisible(), "the measured window was ordered in");
    (harness, window)
}

/// The window keeps its width with a constraint of its split view, so both move.
fn widen(window: &NSWindow, width: f64) {
    let content = window.contentView().expect("the window has content");
    let now = content.frame().size.width;
    if (now - width).abs() < 0.5 {
        return;
    }
    for pin in content.constraints().iter().filter(|pin| {
        pin.firstAttribute() == NSLayoutAttribute::Width
            && pin.secondAttribute() == NSLayoutAttribute::NotAnAttribute
            && pin.relation() == NSLayoutRelation::Equal
            && (pin.constant() - now).abs() < 0.5
    }) {
        pin.setConstant(width);
    }
    window.setContentMaxSize(NSSize::new(width, window.contentMaxSize().height));
    window.setContentSize(NSSize::new(width, HEIGHT));
}

/// Lays the window out before and after the wraps that a new width asks for.
pub fn lay_out(window: &NSWindow) {
    let content = window.contentView().expect("the window has content");
    for _ in 0..3 {
        content.layoutSubtreeIfNeeded();
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.02));
    }
    content.layoutSubtreeIfNeeded();
}

/// Opens every fold of the page. A press builds the page again, so each turn looks for one arrow.
fn open_folds(window: &NSWindow) -> Result<(), String> {
    let content = window.contentView().expect("the window has content");
    for _ in 0..32 {
        let mut closed = None;
        for_each_shown(&content, &mut |view| {
            if let Some(arrow) = view.downcast_ref::<NSButton>()
                && arrow.bezelStyle() == NSBezelStyle::Disclosure
                && arrow.state() == NSControlStateValueOff
                && arrow.isEnabled()
            {
                closed.get_or_insert_with(|| arrow.retain());
            }
        });
        let Some(arrow) = closed else {
            return Ok(());
        };
        // SAFETY: the arrow belongs to the page of this test, on the main thread.
        unsafe { arrow.performClick(None) };
        lay_out(window);
    }
    Err("a fold stays closed after its arrow is pressed".to_owned())
}

/// The name of `page` as the title of the window and the list of pages show it.
fn names(
    harness: &MacHarness,
    window: &NSWindow,
    page: SectionId,
    words: &Localizer,
) -> Vec<String> {
    let name = page.title(words);
    let mut wrong = Vec::new();
    if window.title().to_string() != name {
        wrong.push(format!("the title is {:?}, not {name:?}", window.title()));
    }
    let listed = if harness.narrow() {
        harness.picker_items().contains(&name)
    } else {
        let row = harness
            .sidebar_row(page)
            .and_then(|row| isize::try_from(row).ok());
        let cell = harness
            .sidebar_table()
            .and_then(|table| table.downcast::<NSTableView>().ok())
            .zip(row)
            .and_then(|(table, row)| table.viewAtColumn_row_makeIfNecessary(0, row, true));
        let mut shown = false;
        if let Some(cell) = cell {
            for_each_shown(&cell, &mut |view| {
                shown |= view
                    .downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string() == name);
            });
            wrong.extend(cut_texts(&cell));
        }
        shown
    };
    if !listed {
        wrong.push(format!("the list of pages does not show {name:?}"));
    }
    wrong
}

/// More checks of one laid-out page: what is wrong with it, one line each.
pub type Look = fn(SectionId, &Localizer, &NSView) -> Vec<String>;

/// Opens each of `pages` with its folds open, in every shipped language and at both swept widths,
/// and returns what is wrong with its texts.
pub fn sweep(
    contributed: &[Arc<dyn SectionContribution>],
    pages: &[SectionId],
    model: fn(&'static str, SectionId) -> PreferencesModel,
    look: Look,
) -> Vec<String> {
    let mut wrong = Vec::new();
    for locale in tessera_i18n::shipped_locales() {
        let words = Localizer::with_locale(locale);
        for width in SWEPT_WIDTHS {
            for &page in pages {
                let found = autoreleasepool(|_| {
                    let (harness, window) = open_offscreen(
                        Rc::new(move || model(locale, page)),
                        contributed,
                        width,
                        page,
                    );
                    let content = window.contentView().expect("the window has content");
                    let mut found = names(&harness, &window, page, &words);
                    found.extend(open_folds(&window).err());
                    let needs = content.frame().size.width;
                    if (needs - f64::from(width)).abs() > 0.5 {
                        found.push(format!("the window is {needs} pt wide"));
                    }
                    found.extend(cut_texts(&content));
                    found.extend(look(page, &words, &content));
                    found
                });
                wrong.extend(
                    found
                        .into_iter()
                        .map(|line| format!("{locale}, {width} pt, {}: {line}", page.id())),
                );
            }
        }
    }
    wrong
}
