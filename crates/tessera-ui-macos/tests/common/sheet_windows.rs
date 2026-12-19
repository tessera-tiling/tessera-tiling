// SPDX-License-Identifier: GPL-3.0-or-later
//! What the rule-editor sheet tests share: finding views, listing the
//! windows on screen, and showing a page.
#![allow(dead_code)]

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSAccessibility, NSButton, NSTextField, NSView, NSWindow};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_macos::AppKitRuntimeAdapter;

pub fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
    crate::common::find_any(view, matches)
}

pub fn shown(mtm: MainThreadMarker) -> Vec<Retained<NSWindow>> {
    crate::common::shown_windows(mtm)
}

pub fn titled(view: &NSView, title: &str) -> Option<Retained<NSButton>> {
    crate::common::titled(view, title)
}

/// The preferences window open on `section`, invisible.
pub fn present(
    adapter: &AppKitRuntimeAdapter,
    mtm: MainThreadMarker,
    section: SectionId,
) -> Retained<NSWindow> {
    crate::common::present(adapter, mtm, section)
}

/// How many views of `window` that are not hidden are named `name`, by their accessibility
/// label or their text.
pub fn count(window: &NSWindow, name: &str) -> usize {
    let content = window.contentView().expect("the window has content");
    let mut seen: Vec<Retained<NSView>> = Vec::new();
    // `find` stops at the first match, so the views are counted by asking for one more
    // beyond those already seen.
    loop {
        let next = find(&content, &|view| {
            !view.isHiddenOrHasHiddenAncestor()
                && !seen.iter().any(|old| std::ptr::eq(&**old, view))
                && (view
                    .accessibilityLabel()
                    .is_some_and(|label| label.to_string() == name)
                    || view
                        .downcast_ref::<NSTextField>()
                        .is_some_and(|field| field.stringValue().to_string() == name))
        });
        let Some(view) = next else { break };
        seen.push(view);
    }
    seen.len()
}

/// Whether a view of `window` that is not hidden is named `name`.
pub fn shows(window: &NSWindow, name: &str) -> bool {
    count(window, name) > 0
}
