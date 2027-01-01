// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The scrollable area of a preferences page. A plain `NSView` is the view the
//! window places like every other control; an `NSScrollView` fills it, and the
//! page (a tall column of rows) is its document view, pinned to the top and to
//! both sides of the clip view so it is as wide as the window and as tall as its
//! rows. The page keeps its own subview order, so the key-view loop (Tab) and the
//! VoiceOver order are those of the rows. A window made by [`window`] scrolls the control
//! that takes the keyboard focus into view, whichever way the focus got there (Tab, a click,
//! `makeFirstResponder:`): AppKit does not scroll for `makeFirstResponder:`.

use std::cell::RefCell;

use objc2::Message;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBackingStoreType, NSLayoutConstraint, NSResponder, NSScrollView, NSScrollerStyle, NSView,
    NSWindow, NSWindowStyleMask,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};

use crate::preferences::widgets::{pin_all, view};

/// The cap of the width of the page's column, when the page has one: see [`hold_column_cap`].
struct PageIvars {
    cap: RefCell<Option<(Retained<NSLayoutConstraint>, f64)>>,
}

define_class!(
    // SAFETY: `NSView` has no subclassing requirements beyond the main thread; `PageView`
    // holds a constraint, released with the view on the main thread, and no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    /// The Objective-C class name is part of the surface the conformance tests find the
    /// view by; renaming it needs the tests changed with it.
    #[name = "TesseraPrefsPageView"]
    #[ivars = PageIvars]
    struct PageView;

    impl PageView {
        // The rows are laid out from the top, so the document is flipped.
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        // SAFETY: the signature below is that of `NSView`.
        #[unsafe(method(layout))]
        fn layout(&self) {
            if let Some((cap, most)) = self.ivars().cap.borrow().as_ref() {
                let constant = even_cap(*most, self.bounds().size.width);
                if (cap.constant() - constant).abs() > f64::EPSILON {
                    cap.setConstant(constant);
                }
            }
            // SAFETY: forwarding AppKit's call to `NSView` preserves its behavior.
            let () = unsafe { msg_send![super(self), layout] };
        }
    }
);

/// The widest the column of a `width` page may be under the cap `most` so the room it leaves
/// splits into two whole margins: a column centred in an odd room would start on a half point,
/// which AppKit rounds up, and end a point short of its margin.
fn even_cap(most: f64, width: f64) -> f64 {
    if (width.round() - most).rem_euclid(2.0) == 1.0 {
        most - 1.0
    } else {
        most
    }
}

/// Makes the cap `cap` of the width of the column of `page` (at most `most` points) leave the
/// page an even room, so the centred column keeps the same whole margin at both ends.
pub fn hold_column_cap(page: &NSView, cap: &NSLayoutConstraint, most: f64) {
    if let Some(page) = page.downcast_ref::<PageView>() {
        *page.ivars().cap.borrow_mut() = Some((cap.retain(), most));
        page.setNeedsLayout(true);
    }
}

/// Whether the window is the locked preferences shell: it keeps the declared width and neither
/// zooms nor enters full screen. Every other window of the module keeps AppKit's behavior.
struct PrefsWindowIvars {
    locked: bool,
}

define_class!(
    // SAFETY: `NSWindow` has no subclassing requirements beyond the main thread;
    // `PrefsWindow` holds the `locked` flag and no `Drop`, and the overrides call `super`.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPrefsWindow"]
    #[ivars = PrefsWindowIvars]
    struct PrefsWindow;

    impl PrefsWindow {
        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &AnyObject) {
            if let Some(event) = event.downcast_ref::<objc2_app_kit::NSEvent>() {
                super::focus_ring::follow_input(self, event);
                if self.ivars().locked && crate::preferences::window::order_key(event) {
                    return;
                }
            }
            // SAFETY: AppKit handles the event before we read focus and pointer.
            let _: () = unsafe { msg_send![super(self), sendEvent: event] };
            if self.ivars().locked {
                crate::preferences::window::follow_undo(self);
            }
        }

        #[unsafe(method(undo:))]
        fn undo(&self, sender: Option<&AnyObject>) {
            if self.owns_undo() {
                crate::preferences::window::undo_key(self);
            } else {
                // SAFETY: Forward the original sender to the inherited action.
                let _: () = unsafe { msg_send![super(self), undo: sender] };
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu(&self, item: &objc2_app_kit::NSMenuItem) -> bool {
            if item.action() == Some(objc2::sel!(undo:)) && self.owns_undo() {
                crate::preferences::window::can_undo()
            } else {
                // SAFETY: The window validates other menu actions as usual.
                unsafe { msg_send![super(self), validateMenuItem: item] }
            }
        }

        #[unsafe(method(makeFirstResponder:))]
        fn make_first_responder(&self, responder: Option<&NSResponder>) -> bool {
            // SAFETY: forwarding AppKit's call to `NSWindow` preserves its behavior.
            let accepted: bool = unsafe { msg_send![super(self), makeFirstResponder: responder] };
            if accepted
                && let Some(view) = responder.and_then(|r| r.downcast_ref::<NSView>())
                && view
                    .enclosingScrollView()
                    .and_then(|scroll| scroll.documentView())
                    .is_some_and(|doc| doc.downcast_ref::<PageView>().is_some())
            {
                view.scrollRectToVisible(view.bounds());
            }
            if accepted {
                super::focus_ring::update(self, responder);
                // An assistive technology moves the focus without an event.
                if self.ivars().locked {
                    crate::preferences::window::follow_undo(self);
                }
            }
            accepted
        }

        // The locked shell cannot enter full screen, by the green button, the Window menu or a
        // title-bar double click. Other windows forward to `NSWindow`.
        #[unsafe(method(toggleFullScreen:))]
        fn toggle_full_screen(&self, sender: Option<&AnyObject>) {
            if !self.ivars().locked {
                // SAFETY: forwarding AppKit's call to `NSWindow` preserves its behavior.
                let _: () = unsafe { msg_send![super(self), toggleFullScreen: sender] };
            }
        }

        #[unsafe(method(zoom:))]
        fn zoom(&self, sender: Option<&AnyObject>) {
            if !self.ivars().locked {
                // SAFETY: forwarding AppKit's call to `NSWindow` preserves its behavior.
                let _: () = unsafe { msg_send![super(self), zoom: sender] };
            }
        }

        #[unsafe(method(performZoom:))]
        fn perform_zoom(&self, sender: Option<&AnyObject>) {
            if !self.ivars().locked {
                // SAFETY: forwarding AppKit's call to `NSWindow` preserves its behavior.
                let _: () = unsafe { msg_send![super(self), performZoom: sender] };
            }
        }
    }
);

/// A window of the preferences, with content size `size` and `style`, that reveals the
/// control of a page that takes the keyboard focus. `locked` keeps it from zooming or entering
/// full screen (the preferences shell).
pub fn window(
    mtm: MainThreadMarker,
    size: CGSize,
    style: NSWindowStyleMask,
    locked: bool,
) -> Retained<NSWindow> {
    let this = PrefsWindow::alloc(mtm).set_ivars(PrefsWindowIvars { locked });
    // SAFETY: `initWithContentRect:styleMask:backing:defer:` is valid for a freshly
    // allocated `NSWindow` subclass with a buffered backing store.
    let window: Retained<PrefsWindow> = unsafe {
        msg_send![super(this),
            initWithContentRect: CGRect::new(CGPoint::new(0.0, 0.0), size),
            styleMask: style,
            backing: NSBackingStoreType::Buffered,
            defer: false]
    };
    window.into_super()
}

/// The document view of a page: an `NSView` whose origin is at the top left.
pub fn page_view(mtm: MainThreadMarker) -> Retained<NSView> {
    let this = PageView::alloc(mtm).set_ivars(PageIvars {
        cap: RefCell::new(None),
    });
    // SAFETY: `NSView`'s `initWithFrame:` is valid for a freshly allocated subclass instance.
    let page: Retained<PageView> = unsafe {
        msg_send![super(this), initWithFrame: CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0))]
    };
    page.into_super()
}

/// A vertically scrolling container that holds `page` as its document view.
/// The page must connect its last row to its own bottom edge, which gives the
/// document its height.
pub fn scrollable(page: &NSView, mtm: MainThreadMarker, top: f64) -> Retained<NSView> {
    let container = view(mtm);
    // `.page` starts its head under the title bar, at the padding of its own
    // top (22 pt, 16 pt in the narrow form); the core's tree has no top padding, so the page
    // sits in a document that holds it.
    let document = page_view(mtm);
    document.addSubview(page);
    page.setTranslatesAutoresizingMaskIntoConstraints(false);
    for pin in [
        page.topAnchor()
            .constraintEqualToAnchor_constant(&document.topAnchor(), top),
        page.leadingAnchor()
            .constraintEqualToAnchor(&document.leadingAnchor()),
        page.trailingAnchor()
            .constraintEqualToAnchor(&document.trailingAnchor()),
        page.bottomAnchor()
            .constraintEqualToAnchor(&document.bottomAnchor()),
    ] {
        pin.setActive(true);
    }
    pin_all(&scroll_view(&document, mtm), &container);
    container
}

/// A scroll view that scrolls `page` vertically: `page` is as wide as the scroll view and as
/// tall as its own content, and it must be flipped to start at the top.
pub fn scroll_view(page: &NSView, mtm: MainThreadMarker) -> Retained<NSScrollView> {
    let scroll = NSScrollView::new(mtm);
    scroll.setHasVerticalScroller(true);
    scroll.setHasHorizontalScroller(false);
    // Overlay scrollers float over the page and hide until it overflows. A legacy scroller (the
    // system default with a mouse attached, or "always show scroll bars") would take its own
    // column and narrow the page, so the pages would fit on one host and not on another.
    scroll.setScrollerStyle(NSScrollerStyle::Overlay);
    scroll.setAutohidesScrollers(true);
    // The window background shows through, like the page it replaces.
    scroll.setDrawsBackground(false);
    let clip = scroll.contentView();
    scroll.setDocumentView(Some(page));
    page.setTranslatesAutoresizingMaskIntoConstraints(false);
    // Top-left pin: a document shorter than the viewport sits at the top; the page
    // is flipped (see `page_view`), as the clip view's own origin is the bottom.
    let pins = [
        page.topAnchor().constraintEqualToAnchor(&clip.topAnchor()),
        page.leadingAnchor()
            .constraintEqualToAnchor(&clip.leadingAnchor()),
        page.trailingAnchor()
            .constraintEqualToAnchor(&clip.trailingAnchor()),
    ];
    for pin in &pins {
        pin.setActive(true);
    }
    scroll
}

/// A scroll view that scrolls `document` horizontally when its content is wider than its room,
/// while holding its height to `document`'s own height.
pub fn horizontal_scroll_view(document: &NSView, mtm: MainThreadMarker) -> Retained<NSScrollView> {
    // The pages never scroll sideways: content wider than its room is a fit defect the
    // conformance tests report, so the document is pinned to the clip width.
    let scroll = NSScrollView::new(mtm);
    scroll.setHasVerticalScroller(false);
    scroll.setHasHorizontalScroller(false);
    scroll.setDrawsBackground(false);
    let clip = scroll.contentView();
    scroll.setDocumentView(Some(document));
    document.setTranslatesAutoresizingMaskIntoConstraints(false);
    let pins = [
        document
            .topAnchor()
            .constraintEqualToAnchor(&clip.topAnchor()),
        document
            .bottomAnchor()
            .constraintEqualToAnchor(&clip.bottomAnchor()),
        document
            .leadingAnchor()
            .constraintEqualToAnchor(&clip.leadingAnchor()),
        document
            .widthAnchor()
            .constraintEqualToAnchor(&clip.widthAnchor()),
        scroll
            .heightAnchor()
            .constraintEqualToAnchor(&document.heightAnchor()),
    ];
    for pin in &pins {
        pin.setActive(true);
    }
    scroll
}

impl PrefsWindow {
    fn owns_undo(&self) -> bool {
        self.ivars().locked
            && !self.firstResponder().is_some_and(|r| {
                r.downcast_ref::<objc2_app_kit::NSTextView>().is_some()
                    || r.class().name().to_bytes() == b"TesseraShortcutRecorder"
            })
    }
}

#[cfg(test)]
mod tests {
    use super::even_cap;

    #[test]
    fn the_cap_leaves_an_even_room() {
        assert_eq!(even_cap(704.0, 883.0), 703.0);
        assert_eq!(even_cap(704.0, 826.0), 704.0);
        assert_eq!(even_cap(704.0, 843.0), 703.0);
    }
}
