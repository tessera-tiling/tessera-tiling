// SPDX-License-Identifier: GPL-3.0-or-later
//! The text fields of the window: search keys, the field delegate and the wiring of their edits.

use super::*;

/// What the keys of a search box do besides editing its text.
pub struct SearchKeys {
    /// Return: open the first hit.
    pub submit: Box<dyn Fn()>,
    /// The down arrow: enter the list of hits.
    pub down: Box<dyn Fn()>,
    /// The reader leaves the box (a click elsewhere, Tab).
    pub ended: Box<dyn Fn()>,
}

pub struct FieldIvars {
    pub(in crate::preferences::widgets) on_commit: Box<dyn Fn(&str)>,
    pub(in crate::preferences::widgets) on_change: bool,
    pub(in crate::preferences::widgets) keys: Option<SearchKeys>,
    /// Escape goes to the page's core, which decides what it drops and whether the window
    /// closes; a box with no hook leaves Escape to AppKit.
    pub(in crate::preferences::widgets) escape: Option<EscapeHook>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements; `PrefsFieldDelegate` adds only an
    // ivar and no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPrefsFieldDelegate"]
    #[ivars = FieldIvars]
    pub struct PrefsFieldDelegate;

    // SAFETY: `NSObjectProtocol` has no extra requirements.
    unsafe impl NSObjectProtocol for PrefsFieldDelegate {}

    // SAFETY: `controlTextDidEndEditing:` takes the `NSNotification` and returns nothing,
    // exactly the declared signature.
    unsafe impl NSControlTextEditingDelegate for PrefsFieldDelegate {
        /// Return or focus loss: the text box is the object of the notification.
        #[unsafe(method(controlTextDidEndEditing:))]
        fn control_text_did_end_editing(&self, notification: &NSNotification) {
            if self.ivars().on_change {
                if let Some(keys) = &self.ivars().keys {
                    (keys.ended)();
                }
            } else {
                self.notify(notification);
            }
        }

        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, notification: &NSNotification) {
            if self.ivars().on_change {
                self.notify(notification);
            }
        }
    }

    // SAFETY: `NSTextFieldDelegate` adds only optional methods.
    unsafe impl NSTextFieldDelegate for PrefsFieldDelegate {}

    impl PrefsFieldDelegate {
        /// The action of a search field: its clear mark empties the text and sends the action,
        /// and the text then reaches the page as any edit does.
        #[unsafe(method(reportText:))]
        fn report_text(&self, sender: Option<&AnyObject>) {
            if let Some(field) = sender.and_then(|sender| sender.downcast_ref::<NSTextField>()) {
                (self.ivars().on_commit)(&field.stringValue().to_string());
            }
        }

        /// Return, the down arrow and Escape of a search box; Escape clears a text and
        /// otherwise is left to the window.
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn do_command(&self, field: &NSTextField, _editor: &AnyObject, command: Sel) -> Bool {
            self.handle_command(field, command).into()
        }
    }
);

impl PrefsFieldDelegate {
    /// Whether the search box took `command` (Return, down arrow, Escape with a text).
    pub(super) fn handle_command(&self, field: &NSTextField, command: Sel) -> bool {
        let keys = self.ivars().keys.as_ref();
        if !self.ivars().on_change {
            false
        } else if command == sel!(insertNewline:)
            && let Some(keys) = keys
        {
            (keys.submit)();
            true
        } else if command == sel!(moveDown:)
            && let Some(keys) = keys
        {
            (keys.down)();
            true
        } else if command == sel!(cancelOperation:)
            && let Some(escape) = &self.ivars().escape
        {
            // The page's core answers what Escape drops; with nothing to drop the window closes.
            if escape() == Escape::Pass
                && let Some(window) = field.window()
            {
                window.performClose(None);
            }
            true
        } else {
            false
        }
    }

    pub(super) fn notify(&self, notification: &NSNotification) {
        let Some(object) = notification.object() else {
            return;
        };
        let Some(field) = object.downcast_ref::<NSTextField>() else {
            return;
        };
        (self.ivars().on_commit)(&field.stringValue().to_string());
    }
}

/// A native control with the object that answers it, kept alive together.
pub struct Wired<V, H> {
    pub(in crate::preferences::widgets) control: Retained<V>,
    pub(in crate::preferences::widgets) _handler: Retained<H>,
}

impl<V, H> Wired<V, H> {
    /// The native control.
    pub fn view(&self) -> &V {
        &self.control
    }
}
