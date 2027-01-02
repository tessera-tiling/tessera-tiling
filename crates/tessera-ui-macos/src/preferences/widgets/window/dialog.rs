// SPDX-License-Identifier: GPL-3.0-or-later
//! The content view of a dialog: Escape and Return, and the height that follows the content.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSButton, NSEvent, NSStackView, NSView, NSViewFrameDidChangeNotification, NSWindow,
};
use objc2_core_foundation::{CGRect, CGSize};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObjectProtocol};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::layout::{LayoutSpec, Size, dialog_content_size_within};

use tessera_ui_tables::macos::AppKitTable;

pub struct DialogContentIvars {
    escape: std::cell::RefCell<objc2::rc::Weak<NSButton>>,
    enter: std::cell::RefCell<objc2::rc::Weak<NSButton>>,
    /// The observers that refit the dialog to its content, while the dialog scrolls it.
    follow: std::cell::RefCell<Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>>,
}

impl Drop for DialogContentIvars {
    fn drop(&mut self) {
        for observer in self.follow.get_mut().drain(..) {
            // SAFETY: `observer` came from `addObserverForName:...` on the default center.
            unsafe {
                NSNotificationCenter::defaultCenter()
                    .removeObserver(AsRef::<AnyObject>::as_ref(&*observer));
            }
        }
    }
}

define_class!(
    // SAFETY: `NSView` has no subclassing requirements; `DialogContent` adds only ivars, whose
    // `Drop` takes its observer off the default center.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraDialogContent"]
    #[ivars = DialogContentIvars]
    pub struct DialogContent;

    impl DialogContent {
        // Escape and Return reach the views of a window as key equivalents before the focused
        // view (a text box would keep them); the dialog answers Escape with the button its node
        // names and Return with the window's default button, the one the node names.
        // SAFETY: `performKeyEquivalent:` takes the event and returns a BOOL.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            let key = event
                .modifierFlags()
                .is_empty()
                .then(|| event.charactersIgnoringModifiers())
                .flatten()
                .map(|key| key.to_string());
            let button = match key.as_deref() {
                Some("\u{1b}") => self.ivars().escape.borrow().load(),
                Some("\r") => self.ivars().enter.borrow().load().or_else(|| {
                    self.window()
                        .and_then(|window| window.defaultButtonCell())
                        // SAFETY: the default cell of this window, on the main thread.
                        .and_then(|cell| unsafe { cell.controlView() })
                        .and_then(|view| view.downcast::<NSButton>().ok())
                }),
                _ => None,
            };
            match button {
                Some(button) if button.isEnabled() => {
                    // SAFETY: a button of this dialog, on the main thread; its target is its own.
                    unsafe { button.performClick(None) };
                    true
                }
                // SAFETY: the superclass answers every other key with the same signature.
                _ => unsafe { msg_send![super(self), performKeyEquivalent: event] },
            }
        }
    }
);

impl DialogContent {
    /// The content view of a dialog: Escape anywhere in it presses the escape button.
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(DialogContentIvars {
            escape: std::cell::RefCell::new(objc2::rc::Weak::default()),
            enter: std::cell::RefCell::new(objc2::rc::Weak::default()),
            follow: std::cell::RefCell::new(Vec::new()),
        });
        // SAFETY: `init` is NSView's designated initializer on a freshly allocated instance.
        let view: Retained<Self> = unsafe { msg_send![super(this), init] };
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        view
    }

    /// Makes `button` the one Escape presses.
    pub fn set_escape(&self, button: &NSButton) {
        *self.ivars().escape.borrow_mut() = objc2::rc::Weak::new(button);
    }

    /// Makes `button` the one Return presses, when it is not the window's default button.
    pub fn set_enter(&self, button: &NSButton) {
        *self.ivars().enter.borrow_mut() = objc2::rc::Weak::new(button);
    }

    /// The button Return presses when it is not the window's default button.
    pub fn enter(&self) -> Option<Retained<NSButton>> {
        self.ivars().enter.borrow().load()
    }

    /// Keeps the height of `dialog` on what its content asks, as `.dialog`
    /// grows with its content up to the room `area` leaves (`dialog_content_size_within`): a
    /// part the core adds while it is open (the windows a picked application reaches) shows
    /// without a scroll, the foot buttons stay on it. `stack` is the column the dialog scrolls;
    /// a content its parts hold taller than the dialog asks for its own height.
    pub(super) fn follow(
        &self,
        dialog: &NSWindow,
        stack: &NSStackView,
        layout: LayoutSpec,
        room: Option<Size>,
        below: f64,
    ) {
        stack.setPostsFrameChangedNotifications(true);
        self.setPostsFrameChangedNotifications(true);
        let dialog = objc2::rc::Weak::from_retained(&dialog.retain());
        let column = objc2::rc::Weak::from_retained(&stack.retain());
        let asked = std::cell::Cell::new(stack.frame().size.height + below);
        let block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
            let (Some(dialog), Some(column)) = (dialog.load(), column.load()) else {
                return;
            };
            let Some(content) = dialog.contentView() else {
                return;
            };
            // What the column takes at the width the dialog gives it (its fitting size lays
            // the text out at no width and wraps fewer lines), or the content itself when its
            // parts hold it taller than the dialog. Only what the content asks moves the
            // dialog: a size the user gives it stays.
            let shown = dialog.contentLayoutRect().size.height;
            use tessera_ui::preferences::PreferencesWindowPolicy;
            let fit = PreferencesWindowPolicy::dialog_fit_height(
                content.frame().size.height,
                shown,
                column.frame().size.height,
                below,
            );
            if !PreferencesWindowPolicy::needs_refit(asked.replace(fit), fit) {
                return;
            }
            let width = content.frame().size.width;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let size = dialog_content_size_within(
                &layout,
                &AppKitTable,
                Size {
                    width: width.ceil() as u32,
                    height: fit.ceil() as u32,
                },
                room,
            );
            // An attached sheet keeps its frame on `setContentSize`, which grows only the
            // content past it; the frame is set whole, its top edge where it hangs.
            let frame = dialog.frame();
            let mut grown = dialog.frameRectForContentRect(CGRect::new(
                frame.origin,
                CGSize::new(width, f64::from(size.height)),
            ));
            grown.origin.y = frame.origin.y + frame.size.height - grown.size.height;
            dialog.setFrame_display(grown, true);
            // At the room's cap the frame cannot take the rest, and the window never
            // re-drives its content then: the content is clamped to the room, so the
            // scrolled column takes what the sheet cannot show.
            if PreferencesWindowPolicy::overflows(
                content.frame().size.height,
                f64::from(size.height),
            ) {
                content.setFrameSize(CGSize::new(width, f64::from(size.height)));
            }
        });
        let center = NSNotificationCenter::defaultCenter();
        let observers = [
            AsRef::<AnyObject>::as_ref(stack),
            AsRef::<AnyObject>::as_ref(self),
        ]
        .map(|view| {
            // SAFETY: `NSViewFrameDidChangeNotification` is an AppKit constant; the block is
            // `'static` and touches only the main-thread views it holds weakly, on the thread
            // that posts.
            unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    Some(NSViewFrameDidChangeNotification),
                    Some(view),
                    None,
                    &block,
                )
            }
        });
        for old in self.ivars().follow.replace(observers.into()) {
            // SAFETY: `old` came from `addObserverForName:...` on the default center.
            unsafe { center.removeObserver(AsRef::<AnyObject>::as_ref(&*old)) };
        }
    }
}

/// The room of a dialog: the area of its owner, and for a sheet no taller than the window it
/// hangs from less the owner dialog inset, so its foot never meets the window's edge; what is
/// taller scrolls inside the dialog.
pub(super) fn sheet_room(parent: Option<&NSWindow>, area: Option<Size>) -> Option<Size> {
    let Some(parent) = parent else {
        return area;
    };
    let height = sheet_content_height(parent.contentLayoutRect().size.height);
    Some(area.map_or(
        Size {
            width: u32::MAX,
            height,
        },
        |area| Size {
            width: area.width,
            height: area.height.min(height),
        },
    ))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn sheet_content_height(owner: f64) -> u32 {
    (owner - f64::from(DesignValues::OWNER_DIALOG_EDGE_INSET))
        .max(0.0)
        .floor() as u32
}

#[cfg(test)]
#[test]
fn an_attached_sheet_keeps_the_owner_bottom_inset_at_each_height() {
    assert_eq!(sheet_content_height(540.0), 524);
    assert_eq!(sheet_content_height(780.5), 764);
    assert_eq!(sheet_content_height(12.0), 0);
}
