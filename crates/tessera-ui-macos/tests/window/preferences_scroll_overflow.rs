// SPDX-License-Identifier: GPL-3.0-or-later
//! 14.1.scroll: the scrollable area of a preferences page, measured on the live AppKit views.
//! (a) The vertical scroller is configured to show only on overflow: the page's `NSScrollView`
//! has a vertical scroller that autohides and no horizontal one, and the scroller is hidden
//! exactly when the page fits the viewport (shown, with a knob smaller than its track, when it
//! overflows). Overlay scrollers
//! hide by system setting, so the test asserts these model properties, not pixels. (b) Moving
//! the keyboard focus (`makeFirstResponder`, and Tab through the key-view loop) to a control
//! below the fold scrolls it into view: the clip view's bounds contain the control's frame.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! window is opened through the application's preferences action and made transparent and
//! click-through before the run loop can draw it. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::settle;

    use std::rc::Rc;

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSControl, NSResponder, NSScrollView, NSText,
        NSView, NSWindow,
    };
    use objc2_core_foundation::{CGPoint, CGRect};
    use objc2_foundation::NSSize;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::toolkit::layout::WindowSpec;
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// Slack for the float arithmetic of Auto Layout.
    const EPS: f64 = 0.5;

    fn model() -> PreferencesModel {
        PreferencesModel::new(&Localizer::with_locale("en"))
    }

    fn adapter() -> AppKitRuntimeAdapter {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter
    }

    /// The preferences window on `section`, invisible to the session, at content height
    /// `height` (`None`: the height it opened with) and its fixed width.
    fn present(
        adapter: &AppKitRuntimeAdapter,
        section: SectionId,
        height: Option<f64>,
    ) -> Retained<NSWindow> {
        adapter.activate_action(&preferences_page_action(section));
        let failures = adapter.take_failures();
        assert!(
            failures.is_empty(),
            "{section:?} did not open: {failures:?}"
        );
        let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main"));
        let window = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        if let Some(height) = height {
            let width = window.contentMinSize().width;
            window.setContentSize(NSSize::new(width, height));
        }
        settle(&window);
        window
    }

    fn class_of(view: &NSView) -> String {
        view.class().name().to_string_lossy().into_owned()
    }

    /// The scroll view of the page on screen and the page it scrolls.
    fn page_scroll(window: &NSWindow) -> (Retained<NSScrollView>, Retained<NSView>) {
        fn find(view: &NSView) -> Option<Retained<NSScrollView>> {
            if view.isHidden() {
                return None;
            }
            if let Some(scroll) = view.downcast_ref::<NSScrollView>()
                && let Some(doc) = scroll.documentView()
                && class_of(&doc) == "TesseraPrefsPageView"
            {
                return Some(scroll.retain());
            }
            view.subviews().iter().find_map(|child| find(&child))
        }
        let content = window.contentView().expect("content");
        let scroll = find(&content).expect("the page's scroll view");
        let doc = scroll.documentView().expect("the page");
        (scroll, doc)
    }

    /// The part of the page the viewport shows, in the page's coordinates.
    fn visible(scroll: &NSScrollView) -> CGRect {
        scroll.contentView().bounds()
    }

    fn frame_in(doc: &NSView, view: &NSView) -> CGRect {
        doc.convertRect_fromView(view.bounds(), Some(view))
    }

    fn contains(outer: CGRect, inner: CGRect) -> bool {
        inner.origin.y >= outer.origin.y - EPS
            && inner.origin.y + inner.size.height <= outer.origin.y + outer.size.height + EPS
    }

    fn scroll_to_top(scroll: &NSScrollView) {
        let clip = scroll.contentView();
        clip.scrollToPoint(CGPoint::new(0.0, 0.0));
        scroll.reflectScrolledClipView(&clip);
    }

    /// (a): on every page and at each size the scroller is configured to show on overflow
    /// only, and the scroller is hidden exactly when the page fits. Returns the
    /// sections that overflowed.
    fn scroller_shows_only_on_overflow(
        adapter: &AppKitRuntimeAdapter,
        height: Option<f64>,
        size: &str,
    ) -> Vec<SectionId> {
        let mut overflowed = Vec::new();
        for section in SectionId::all().iter().copied() {
            let window = present(adapter, section, height);
            let (scroll, doc) = page_scroll(&window);
            let page = doc.frame().size.height;
            let viewport = visible(&scroll).size.height;
            let overflows = page > viewport + EPS;
            let name = format!("{section:?} at {size}");
            assert!(scroll.hasVerticalScroller(), "{name}: no vertical scroller");
            assert!(
                scroll.autohidesScrollers(),
                "{name}: the scroller does not autohide"
            );
            assert!(
                !scroll.hasHorizontalScroller(),
                "{name}: a horizontal scroller"
            );
            let scroller = scroll.verticalScroller().expect("a vertical scroller");
            let knob = scroller.knobProportion();
            let hidden = scroller.isHidden();
            if overflows {
                assert!(
                    !hidden && knob > 0.0 && knob < 1.0,
                    "{name}: overflows ({page} > {viewport}) but scroller hidden {hidden}, knob {knob}"
                );
                overflowed.push(section);
            } else {
                assert!(
                    hidden,
                    "{name}: fits ({page} <= {viewport}) but the scroller is shown"
                );
                assert!(
                    visible(&scroll).origin.y.abs() <= EPS,
                    "{name}: a page that fits sits at the top"
                );
            }
            window.close();
        }
        overflowed
    }

    /// The enabled controls of the page that take keyboard focus, in document order.
    fn focusable(view: &NSView, out: &mut Vec<Retained<NSView>>) {
        if view.isHiddenOrHasHiddenAncestor() {
            return;
        }
        if let Some(control) = view.downcast_ref::<NSControl>()
            && control.isEnabled()
            && view.acceptsFirstResponder()
        {
            out.push(view.retain());
        }
        for child in view.subviews() {
            focusable(&child, out);
        }
    }

    /// (b), `makeFirstResponder`: the control lowest on the page, off screen at the floor,
    /// is on screen once it holds the focus.
    fn focus_scrolls_into_view(adapter: &AppKitRuntimeAdapter, section: SectionId) {
        let window = present(adapter, section, Some(window_floor(adapter, section)));
        let (scroll, doc) = page_scroll(&window);
        scroll_to_top(&scroll);
        let mut controls = Vec::new();
        focusable(&doc, &mut controls);
        let lowest = controls
            .iter()
            .max_by(|a, b| {
                let bottom = |v: &Retained<NSView>| {
                    let frame = frame_in(&doc, v);
                    frame.origin.y + frame.size.height
                };
                bottom(a).total_cmp(&bottom(b))
            })
            .unwrap_or_else(|| panic!("{section:?}: no control takes focus"));
        let frame = frame_in(&doc, lowest);
        assert!(
            !contains(visible(&scroll), frame),
            "{section:?}: the lowest control is already on screen, the page does not overflow"
        );
        let responder: &NSResponder = lowest;
        assert!(
            window.makeFirstResponder(Some(responder)),
            "{section:?}: the lowest control refused the focus"
        );
        settle(&window);
        let frame = frame_in(&doc, lowest);
        assert!(
            contains(visible(&scroll), frame),
            "{section:?}: focus on a control below the fold (y {:.1}..{:.1}) left the viewport at {:?}",
            frame.origin.y,
            frame.origin.y + frame.size.height,
            visible(&scroll)
        );
        window.close();
    }

    /// The view that holds the keyboard focus in `window`. A text box being edited answers with
    /// the shared field editor, which has no key view after it: the box the editor edits (its
    /// delegate) is the view the key loop moves on from.
    fn focus_holder(window: &NSWindow) -> Option<Retained<NSView>> {
        let responder = window.firstResponder()?;
        let editor = AsRef::<AnyObject>::as_ref(&*responder)
            .downcast_ref::<NSText>()
            .filter(|text| text.isFieldEditor());
        let Some(editor) = editor else {
            return responder.downcast::<NSView>().ok();
        };
        // SAFETY: reads the delegate of a live text object on the main thread.
        unsafe { editor.delegate() }?.downcast::<NSView>().ok()
    }

    /// (b), Tab: every key view the loop reaches inside the page is on screen once Tab moves
    /// the focus to it. The walk ends when Tab leaves the page or comes back to the first key
    /// view. Returns how many moves scrolled the page.
    fn tab_scrolls_into_view(adapter: &AppKitRuntimeAdapter, section: SectionId) -> usize {
        let window = present(adapter, section, Some(window_floor(adapter, section)));
        let (scroll, doc) = page_scroll(&window);
        // The window never became key in this process, so AppKit has not built the loop.
        window.recalculateKeyViewLoop();
        scroll_to_top(&scroll);
        // SAFETY: a plain getter of a view of the window, on the main thread.
        let first = unsafe { doc.nextValidKeyView() }
            .unwrap_or_else(|| panic!("{section:?}: no key view in the page"));
        let responder: &NSResponder = &first;
        assert!(window.makeFirstResponder(Some(responder)));
        let mut below = 0;
        for step in 0..200 {
            let before = visible(&scroll).origin.y;
            let held = focus_holder(&window).unwrap_or_else(|| first.clone());
            window.selectKeyViewFollowingView(&held);
            settle(&window);
            let Some(current) = focus_holder(&window).filter(|view| view.isDescendantOf(&doc))
            else {
                break;
            };
            if current == first {
                break;
            }
            let frame = frame_in(&doc, &current);
            below += usize::from((visible(&scroll).origin.y - before).abs() > EPS);
            assert!(
                contains(visible(&scroll), frame),
                "{section:?}: Tab {step} to a {} (y {:.1}..{:.1}) left the viewport at {:?}",
                class_of(&current),
                frame.origin.y,
                frame.origin.y + frame.size.height,
                visible(&scroll)
            );
        }
        window.close();
        below
    }

    /// The floor of the content height: the window cannot go below it.
    fn window_floor(adapter: &AppKitRuntimeAdapter, section: SectionId) -> f64 {
        let window = present(adapter, section, None);
        let floor = window.contentMinSize().height;
        window.close();
        floor
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = adapter();
        use tessera_backend_test_support::live_session::{exit_unrun, skip};
        let wanted = f64::from(WindowSpec::PREFERENCES.height());
        let screen = crate::common::visible_screen_height(mtm);
        let available = screen.map_or(wanted, |screen| wanted.min(screen));
        let full_height = available == wanted;
        let keyboard_navigation = app.isFullKeyboardAccessEnabled();

        autoreleasepool(|_| {
            let floor = window_floor(&adapter, SectionId::Spacing);
            let tall = scroller_shows_only_on_overflow(&adapter, Some(available), "default size");
            let short = scroller_shows_only_on_overflow(&adapter, Some(floor), "the floor");
            if full_height {
                assert!(
                    SectionId::all().len() > tall.len(),
                    "a page fits at the default size, so its scroller is hidden: {tall:?}"
                );
                assert!(
                    tall.iter().all(|section| short.contains(section)) && short.len() > tall.len(),
                    "a smaller window overflows more pages ({floor} pt): {tall:?} then {short:?}"
                );
                println!("test scroller_shows_only_on_overflow ... ok");
            } else {
                skip(
                    "scroller_shows_only_on_overflow at the default height",
                    &format!(
                        "need {wanted} pt, have {available} pt; checked page and scrollbar geometry at the available height and {floor} pt floor"
                    ),
                );
            }
        });

        autoreleasepool(|_| {
            if keyboard_navigation {
                let below = tab_scrolls_into_view(&adapter, SectionId::Spacing);
                assert!(below > 0, "Tab never reached a control below the fold");
                println!("test tab_below_the_fold_scrolls_into_view ... ok");
            } else {
                skip(
                    "tab_below_the_fold_scrolls_into_view",
                    "keyboard navigation: need 1, have 0",
                );
            }
        });

        autoreleasepool(|_| {
            focus_scrolls_into_view(&adapter, SectionId::Spacing);
            println!("test focus_below_the_fold_scrolls_into_view ... ok");
        });
        if !full_height || !keyboard_navigation {
            exit_unrun(
                "preferences_scroll_overflow",
                "the reported height and keyboard navigation",
                &format!(
                    "visible height {available}/{wanted} pt; keyboard navigation {}/1",
                    u8::from(keyboard_navigation)
                ),
            );
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
