// SPDX-License-Identifier: GPL-3.0-or-later
//! Layouts cycle rows: a row dragged onto another row of the cycle shows a line at the edge it
//! would land at, leaves nothing behind when the drag ends elsewhere, and moves its layout to the
//! place of the other row when it is dropped there.
//!
//! `harness = false`: the windows are `NSView`s that only exist on the process main thread.
//! Needs a macOS session with a window server. The drag session itself starts only from a real
//! mouse drag; the rows here take the drag through the destination calls AppKit makes.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{channels, run_case, spin_pooled};
    use std::cell::RefCell;
    use std::rc::Rc;

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSDragOperation, NSEvent,
        NSEventModifierFlags, NSEventType, NSView, NSWindow,
    };
    use objc2_foundation::{NSSize, NSString};
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    define_class!(
        // SAFETY: `NSObject` has no subclassing requirements; the ivar is the dragged row,
        // released on the main thread.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "TesseraTestRowDrag"]
        #[ivars = Retained<NSView>]
        struct RowDrag;

        unsafe impl NSObjectProtocol for RowDrag {}

        // Only what a row asks of a drag: the view it started from. The class declares no
        // `NSDraggingInfo`, whose other required methods no row calls.
        impl RowDrag {
            #[unsafe(method_id(draggingSource))]
            fn dragging_source(&self) -> Option<Retained<AnyObject>> {
                Some(Retained::into_super(Retained::into_super(self.ivars().retain())).into())
            }
        }
    );

    impl RowDrag {
        fn of(mtm: MainThreadMarker, row: &NSView) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(row.retain());
            // SAFETY: `this` is a freshly allocated subclass of `NSObject`.
            unsafe { msg_send![super(this), init] }
        }
    }

    fn shown(mtm: MainThreadMarker) -> Vec<Retained<NSWindow>> {
        NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .filter(|window| window.isVisible())
            .collect()
    }

    /// Opens the Layouts page with the first layout of the cycle shown; every change the window
    /// submits lands in the list it answers.
    fn open(
        mtm: MainThreadMarker,
    ) -> (
        AppKitRuntimeAdapter,
        Retained<NSWindow>,
        Rc<RefCell<Vec<PreferencesChange>>>,
    ) {
        let model = || {
            let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
            model.per_workspace_layouts = false;
            model.selected_layout = model.layouts.active_cycle[0];
            model
        };
        let submitted = Rc::new(RefCell::new(Vec::new()));
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let sink = Rc::clone(&submitted);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(move |change: PreferencesChange| {
                sink.borrow_mut().push(change);
                Ok(())
            }),
        );
        autoreleasepool(|_| {
            adapter.activate_action(&preferences_page_action(SectionId::Layouts));
        });
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the window did not open: {failures:?}");
        let window = shown(mtm)
            .into_iter()
            .next()
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        window.setContentSize(NSSize::new(960.0, 780.0));
        spin_pooled();
        (adapter, window, submitted)
    }

    /// The rows of the cycle, in order: the first view of the page shown that holds rows.
    fn cycle_rows(view: &NSView) -> Option<Vec<Retained<NSView>>> {
        if view.isHidden() {
            return None;
        }
        let rows: Vec<Retained<NSView>> = view
            .subviews()
            .iter()
            .filter(|row| row.class().name().to_bytes() == b"TesseraTurningStack")
            .collect();
        if rows.len() > 1 {
            return Some(rows);
        }
        view.subviews().iter().find_map(|child| cycle_rows(&child))
    }

    /// The pixels in the middle of the top and the bottom edge of `row`, as the window draws it.
    fn edges(row: &NSView) -> ([i32; 4], [i32; 4]) {
        let bounds = row.bounds();
        let bitmap = row
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .expect("a bitmap for the row");
        row.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        let x = bitmap.pixelsWide() / 2;
        let pixel = |y| {
            let color = bitmap.colorAtX_y(x, y).expect("a pixel of the row");
            let [r, g, b] = channels(&color);
            #[allow(clippy::cast_possible_truncation)]
            let a = (color.alphaComponent() * 255.0).round() as i32;
            [r, g, b, a]
        };
        // The rows of a bitmap run from the top.
        (pixel(0), pixel(bitmap.pixelsHigh() - 1))
    }

    fn hover(row: &NSView, drag: &RowDrag) -> NSDragOperation {
        let info: &AnyObject = drag.as_ref();
        // SAFETY: `draggingEntered:` is the destination call AppKit makes on the main thread.
        let operation = unsafe { msg_send![row, draggingEntered: info] };
        spin_pooled();
        operation
    }

    fn a_dragged_row_lands_at_the_place_of_the_row_it_is_dropped_on(mtm: MainThreadMarker) {
        let (_adapter, window, submitted) = open(mtm);
        let content = window.contentView().expect("the window has content");
        content.layoutSubtreeIfNeeded();
        let rows = cycle_rows(&content).expect("the page shows the cycle");
        assert!(rows.len() > 2, "the cycle shows {} rows", rows.len());
        let taken: Vec<String> = rows[0]
            .registeredDraggedTypes()
            .iter()
            .map(|kind| kind.to_string())
            .collect();
        assert_eq!(taken.len(), 1, "a cycle row takes {taken:?}");

        let (top, bottom) = edges(&rows[2]);
        let down = RowDrag::of(mtm, &rows[0]);
        assert_eq!(hover(&rows[2], &down), NSDragOperation::Move);
        let (hover_top, hover_bottom) = edges(&rows[2]);
        assert!(
            hover_bottom != bottom && hover_top == top,
            "a row dragged down shows no line after the row under it: top {top:?} -> \
             {hover_top:?}, bottom {bottom:?} -> {hover_bottom:?}"
        );
        // The pointer leaves the row, as when Escape ends the drag or it ends on no row.
        // SAFETY: `draggingExited:` is the destination call AppKit makes on the main thread.
        let _: () =
            unsafe { msg_send![&*rows[2], draggingExited: AsRef::<AnyObject>::as_ref(&*down)] };
        spin_pooled();
        assert_eq!(
            edges(&rows[2]),
            (top, bottom),
            "the line stays after the drag left"
        );

        let up = RowDrag::of(mtm, &rows[2]);
        let (first_top, first_bottom) = edges(&rows[0]);
        assert_eq!(hover(&rows[0], &up), NSDragOperation::Move);
        let (hover_top, hover_bottom) = edges(&rows[0]);
        assert!(
            hover_top != first_top && hover_bottom == first_bottom,
            "a row dragged up shows no line before the row under it"
        );
        // SAFETY: `draggingEnded:` is the call AppKit makes when the drag ends anywhere.
        let _: () =
            unsafe { msg_send![&*rows[0], draggingEnded: AsRef::<AnyObject>::as_ref(&*up)] };
        spin_pooled();
        assert_eq!(
            edges(&rows[0]),
            (first_top, first_bottom),
            "the line stays after the drag"
        );

        let itself = RowDrag::of(mtm, &rows[1]);
        assert_eq!(
            hover(&rows[1], &itself),
            NSDragOperation::None,
            "a row takes itself"
        );
        assert!(
            submitted.borrow().is_empty(),
            "a drag that ends on no row moved a layout"
        );

        hover(&rows[2], &down);
        // SAFETY: `performDragOperation:` is the call AppKit makes on a drop, on the main thread.
        let dropped: Bool = unsafe {
            msg_send![&*rows[2], performDragOperation: AsRef::<AnyObject>::as_ref(&*down)]
        };
        spin_pooled();
        assert!(dropped.as_bool(), "the row refused the drop");
        let mut cycle = crate::common::mac_model(&Localizer::with_locale("en"))
            .layouts
            .active_cycle;
        let moved = cycle.remove(0);
        cycle.insert(2, moved);
        let cycles: Vec<_> = submitted
            .borrow()
            .iter()
            .filter_map(|change| match change {
                PreferencesChange::SetLayoutCycle(cycle) => Some(cycle.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            cycles,
            vec![cycle],
            "the drop did not move the first layout to the third place"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    fn key_down(window: &NSWindow, row: &NSView, code: u16, flags: NSEventModifierFlags) {
        let text = NSString::new();
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            objc2_core_foundation::CGPoint::ZERO,
            flags,
            0.0,
            window.windowNumber(),
            None,
            &text,
            &text,
            false,
            code,
        )
        .expect("a key event");
        // SAFETY: `keyDown:` is the call AppKit makes on the row that holds the focus.
        let _: () = unsafe { msg_send![row, keyDown: &*event] };
        spin_pooled();
    }

    /// The cycles the window submitted so far.
    fn cycles(
        submitted: &RefCell<Vec<PreferencesChange>>,
    ) -> Vec<Vec<tessera_core::layout::LayoutId>> {
        submitted
            .borrow()
            .iter()
            .filter_map(|change| match change {
                PreferencesChange::SetLayoutCycle(cycle) => Some(cycle.clone()),
                _ => None,
            })
            .collect()
    }

    fn cycle_rows_of(window: &NSWindow) -> Vec<Retained<NSView>> {
        let content = window.contentView().expect("the window has content");
        content.layoutSubtreeIfNeeded();
        cycle_rows(&content).expect("the page shows the cycle")
    }

    /// Arrow keys carry the function flag as the keyboard sends them.
    fn option() -> NSEventModifierFlags {
        NSEventModifierFlags::Option | NSEventModifierFlags::Function
    }

    fn a_click_on_a_cycle_row_gives_it_the_keyboard_focus(mtm: MainThreadMarker) {
        let (_adapter, window, _submitted) = open(mtm);
        let rows = cycle_rows_of(&window);
        let click = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            objc2_app_kit::NSEventType::LeftMouseDown,
            objc2_core_foundation::CGPoint::new(4.0, 4.0),
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
        .expect("a mouse event");
        // SAFETY: `mouseDown:` is the call AppKit makes on the row under the pointer.
        let _: () = unsafe { msg_send![&*rows[1], mouseDown: &*click] };
        spin_pooled();
        let rows = cycle_rows_of(&window);
        let focused = window.firstResponder().expect("a first responder");
        let focused: *const NSView = std::ptr::from_ref(&*focused).cast();
        assert!(
            rows.iter()
                .any(|row| std::ptr::eq(Retained::as_ptr(row), focused)),
            "a click on a cycle row did not make a cycle row the first responder"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    fn option_up_moves_a_row_earlier_and_other_arrows_move_nothing(mtm: MainThreadMarker) {
        let (_adapter, window, submitted) = open(mtm);
        let rows = cycle_rows_of(&window);
        // The plain arrows, Shift and Option, and Command and Option, ask for no move.
        key_down(&window, &rows[1], 125, NSEventModifierFlags::Function);
        key_down(&window, &rows[1], 126, NSEventModifierFlags::Function);
        key_down(
            &window,
            &rows[1],
            126,
            option() | NSEventModifierFlags::Shift,
        );
        key_down(
            &window,
            &rows[1],
            125,
            option() | NSEventModifierFlags::Command,
        );
        assert!(
            cycles(&submitted).is_empty(),
            "a key other than Option and an arrow moved a layout"
        );
        key_down(&window, &rows[1], 126, option());
        let mut cycle = crate::common::mac_model(&Localizer::with_locale("en"))
            .layouts
            .active_cycle;
        let moved = cycle.remove(1);
        cycle.insert(0, moved);
        assert_eq!(
            cycles(&submitted),
            vec![cycle],
            "Option and Up did not move the second layout earlier"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    fn alt_down_on_a_cycle_row_moves_its_layout_one_place_later(mtm: MainThreadMarker) {
        let (_adapter, window, submitted) = open(mtm);
        let rows = cycle_rows_of(&window);
        // SAFETY: `acceptsFirstResponder` is a plain query on the main thread.
        let takes: Bool = unsafe { msg_send![&*rows[0], acceptsFirstResponder] };
        assert!(takes.as_bool(), "a cycle row takes the keyboard focus");
        // 125 is the down arrow.
        key_down(&window, &rows[0], 125, option());
        let mut cycle = crate::common::mac_model(&Localizer::with_locale("en"))
            .layouts
            .active_cycle;
        let moved = cycle.remove(0);
        cycle.insert(1, moved);
        assert_eq!(
            cycles(&submitted),
            vec![cycle],
            "Alt and the down arrow did not move the first layout one place later"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let passed = [
            run_case(
                mtm,
                "a_dragged_row_lands_at_the_place_of_the_row_it_is_dropped_on",
                || a_dragged_row_lands_at_the_place_of_the_row_it_is_dropped_on(mtm),
            ),
            run_case(
                mtm,
                "a_click_on_a_cycle_row_gives_it_the_keyboard_focus",
                || a_click_on_a_cycle_row_gives_it_the_keyboard_focus(mtm),
            ),
            run_case(
                mtm,
                "option_up_moves_a_row_earlier_and_other_arrows_move_nothing",
                || option_up_moves_a_row_earlier_and_other_arrows_move_nothing(mtm),
            ),
            run_case(
                mtm,
                "alt_down_on_a_cycle_row_moves_its_layout_one_place_later",
                || alt_down_on_a_cycle_row_moves_its_layout_one_place_later(mtm),
            ),
        ];
        crate::common::finish(&passed);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
