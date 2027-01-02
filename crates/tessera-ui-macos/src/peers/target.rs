// SPDX-License-Identifier: GPL-3.0-or-later
//! The target-action object that reports a control's input to the event sink.

use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSButton, NSColorWell, NSControl, NSControlStateValueOn, NSControlTextEditingDelegate,
    NSPopUpButton, NSSwitch, NSTextField, NSTextFieldDelegate,
};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSString};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::state::Escape;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::input::{BoxAct, BoxKey, box_act};

use super::EscapeHook;
use super::number::Stepper;

pub(super) struct TargetIvars {
    pub(super) node: NodeId,
    pub(super) kind: NodeKind,
    pub(super) events: EventSink,
    pub(super) escape: Option<EscapeHook>,
    /// The box between the buttons this target reports for.
    pub(super) stepped_box: Option<Retained<NSTextField>>,
    /// Minus and plus of the box this target reports for.
    pub(super) stepper: Option<Rc<Stepper>>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements; the class adds only an ivar and no
    // `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraControlTarget"]
    #[ivars = TargetIvars]
    pub(super) struct ControlTarget;

    // SAFETY: `NSObjectProtocol` has no extra requirements.
    unsafe impl NSObjectProtocol for ControlTarget {}

    impl ControlTarget {
        /// The user acted on the control: report its node and what it reads now.
        #[unsafe(method(act:))]
        fn act(&self, sender: &NSControl) {
            let TargetIvars {
                node,
                kind,
                events,
                stepped_box,
                ..
            } = self.ivars();
            let input = match stepped_box {
                // The tag of a button holds its step: the core says what the step comes to.
                Some(field) => Some(Edit::Step {
                    by: sender.tag().signum() as i32,
                    typed: box_text(field),
                }),
                None => input_of(*kind, sender),
            };
            if let Some(input) = input {
                events(UiEvent::Control {
                    node: node.clone(),
                    input,
                });
            }
        }

        /// Escape in the box goes to the page's hook, which answers what the page dropped; with
        /// nothing to drop the window of the box closes. Any other key is the box's own.
        /// The keys of the box of a stepper: the core says what each does with the text in it.
        /// Escape in any other box is the page's to answer.
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn do_command(&self, control: &NSControl, _editor: &AnyObject, command: Sel) -> Bool {
            if let Some(stepper) = &self.ivars().stepper
                && let Some(field) = control.downcast_ref::<NSTextField>()
            {
                let key = if command == sel!(insertNewline:) {
                    Some(BoxKey::Return)
                } else if command == sel!(cancelOperation:) {
                    Some(BoxKey::Escape)
                } else if command == sel!(moveUp:) {
                    Some(BoxKey::Up)
                } else if command == sel!(moveDown:) {
                    Some(BoxKey::Down)
                } else {
                    None
                };
                let typed = box_text(field);
                if let Some(act) = key.and_then(|key| box_act(key, stepper.edited(&typed))) {
                    match act {
                        // The text counts, also the number in use on Return: the core then takes
                        // an old reason away.
                        BoxAct::Keep => self.report(Edit::Text(typed)),
                        // The number in use comes back, and the window stays open.
                        BoxAct::Drop => {
                            let shown = stepper.shown();
                            restore_text(field, &shown);
                            stepper.typing();
                            stepper.follow(&shown);
                        }
                        BoxAct::Step(by) => self.report(Edit::Step { by, typed }),
                    }
                    return Bool::YES;
                }
            }
            let Some(escape) = self.ivars().escape.as_ref() else {
                return Bool::NO;
            };
            if command != sel!(cancelOperation:) {
                return Bool::NO;
            }
            if escape() == Escape::Pass
                && let Some(window) = control.window()
            {
                window.performClose(None);
            }
            Bool::YES
        }
    }

    // SAFETY: `controlTextDidChange:` takes the `NSNotification` and returns nothing, the
    // declared signature; every other method is optional.
    unsafe impl NSControlTextEditingDelegate for ControlTarget {
        /// The reader left the box of a stepper: its text counts when it differs from the number
        /// in use. This is the core's `FocusLeft`, one report for the end of typing.
        #[unsafe(method(controlTextDidEndEditing:))]
        fn left(&self, notification: &NSNotification) {
            let Some(stepper) = &self.ivars().stepper else {
                return;
            };
            let Some(object) = notification.object() else {
                return;
            };
            let Some(field) = object.downcast_ref::<NSTextField>() else {
                return;
            };
            let typed = box_text(field);
            if stepper.edited(&typed) && !stepper.already(&typed) {
                self.report(Edit::Text(typed));
            }
        }

        /// The reader typed: minus and plus follow the number now in the box.
        #[unsafe(method(controlTextDidChange:))]
        fn typed(&self, notification: &NSNotification) {
            if let Some(stepper) = &self.ivars().stepper
                && let Some(field) = notification
                    .object()
                    .and_then(|object| object.downcast::<NSTextField>().ok())
            {
                stepper.typing();
                stepper.follow(&box_text(&field));
            }
        }
    }

    // SAFETY: `NSTextFieldDelegate` adds only optional methods.
    unsafe impl NSTextFieldDelegate for ControlTarget {}
);

impl ControlTarget {
    /// What the reader did to the control, reported to the core as its node.
    fn report(&self, input: Edit) {
        if let Some(stepper) = &self.ivars().stepper {
            match &input {
                Edit::Text(typed) | Edit::Step { typed, .. } => stepper.claimed(typed),
                _ => {}
            }
        }
        (self.ivars().events)(UiEvent::Control {
            node: self.ivars().node.clone(),
            input,
        });
    }

    /// Makes `control` report to `events` as `node`, of `kind`. AppKit sends the action only
    /// for the user's input, never for a value the program sets, so an update of the tree
    /// reports nothing back and the target needs no reentrancy guard.
    pub(super) fn wire(
        control: &NSControl,
        node: &ResolvedNode,
        kind: NodeKind,
        events: &EventSink,
        escape: Option<&EscapeHook>,
    ) -> Retained<Self> {
        Self::wire_over(control, node, kind, events, escape, None, None)
    }

    /// As [`wire`](Self::wire) for the box of a number, which also tells `stepper` what is typed.
    pub(super) fn wire_box(
        field: &NSTextField,
        node: &ResolvedNode,
        events: &EventSink,
        escape: Option<&EscapeHook>,
        stepper: Option<&Rc<Stepper>>,
    ) -> Retained<Self> {
        Self::wire_over(field, node, NodeKind::Number, events, escape, None, stepper)
    }

    /// Makes `button` report its step to `events` as `node`, with what the `field` beside it
    /// reads.
    pub(super) fn wire_step(
        button: &NSButton,
        field: &Retained<NSTextField>,
        node: &ResolvedNode,
        events: &EventSink,
        stepper: &Rc<Stepper>,
    ) -> Retained<Self> {
        Self::wire_over(
            button,
            node,
            NodeKind::Number,
            events,
            None,
            Some(field),
            Some(stepper),
        )
    }

    fn wire_over(
        control: &NSControl,
        node: &ResolvedNode,
        kind: NodeKind,
        events: &EventSink,
        escape: Option<&EscapeHook>,
        stepped_box: Option<&Retained<NSTextField>>,
        stepper: Option<&Rc<Stepper>>,
    ) -> Retained<Self> {
        let this = Self::alloc(MainThreadMarker::from(control)).set_ivars(TargetIvars {
            node: node.id.clone(),
            kind,
            events: Rc::clone(events),
            escape: escape.cloned(),
            stepped_box: stepped_box.cloned(),
            stepper: stepper.cloned(),
        });
        // SAFETY: `NSObject`'s `init` is valid for a freshly allocated subclass instance.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        // SAFETY: the target is held by the peer, which outlives the control's use of it;
        // `act:` takes the sender, as an action does.
        unsafe {
            control.setTarget(Some(&this));
            control.setAction(Some(sel!(act:)));
        }
        if (escape.is_some() || stepper.is_some())
            && let Some(field) = control.downcast_ref::<NSTextField>()
        {
            // SAFETY: the target is held by the peer, which outlives the field's use of it.
            unsafe { field.setDelegate(Some(ProtocolObject::from_ref(&*this))) };
        }
        this
    }
}

/// Puts `shown` back into the box of a stepper, its editor open or not.
pub(super) fn restore_text(field: &NSTextField, shown: &str) {
    let text = NSString::from_str(shown);
    match field.currentEditor() {
        Some(editor) => editor.setString(&text),
        None => field.setStringValue(&text),
    }
}

/// What the box reads right now: the editor's text while the reader types in it.
pub(super) fn box_text(field: &NSTextField) -> String {
    match field.currentEditor() {
        Some(editor) => editor.string().to_string(),
        None => field.stringValue().to_string(),
    }
}

/// What the native control of a node of `kind` reads: the raw input, never the change.
fn input_of(kind: NodeKind, control: &NSControl) -> Option<Edit> {
    let on = |state| state == NSControlStateValueOn;
    match kind {
        // A switch is an `NSSwitch`, or the check box a `Look::Checkbox` switch is drawn as.
        NodeKind::Switch => Some(Edit::Toggle(match control.downcast_ref::<NSSwitch>() {
            Some(switch) => on(switch.state()),
            None => on(control.downcast_ref::<NSButton>()?.state()),
        })),
        NodeKind::Radio => {
            on(control.downcast_ref::<NSButton>()?.state()).then_some(Edit::Toggle(true))
        }
        NodeKind::Choice => usize::try_from(
            control
                .downcast_ref::<NSPopUpButton>()?
                .indexOfSelectedItem(),
        )
        .ok()
        .map(Edit::Choice),
        // Item 0 of a pull-down is its title; the options follow it.
        NodeKind::MenuButton => usize::try_from(
            control
                .downcast_ref::<NSPopUpButton>()?
                .indexOfSelectedItem(),
        )
        .ok()
        .and_then(|index| index.checked_sub(1))
        .map(Edit::Choice),
        // The knob sends its position, the box the text typed in it; the model decides the value.
        NodeKind::Number => match control.downcast_ref::<NSTextField>() {
            Some(field) => Some(Edit::Text(field.stringValue().to_string())),
            None => u32::try_from(control.integerValue()).ok().map(Edit::Number),
        },
        NodeKind::Color => control
            .downcast_ref::<NSColorWell>()
            .and_then(|well| super::controls::hex_of_color(&well.color()))
            .map(Edit::Text),
        NodeKind::Entry | NodeKind::TextField => {
            Some(Edit::Text(control.stringValue().to_string()))
        }
        // A press carries no value of its own: the page the node belongs to reads the node id
        // and decides what the chip, the button or the fold header stands for.
        NodeKind::Chip | NodeKind::Button | NodeKind::Fold => Some(Edit::Press),
        _ => None,
    }
}
