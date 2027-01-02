// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut recorder: a key-capture field that reports the chord it reads.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSBezierPath, NSButton, NSColor, NSEvent, NSEventModifierFlags,
    NSFocusRingType, NSFont, NSLayoutConstraint, NSLayoutPriorityRequired, NSStackView,
    NSTextField, NSView,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use tessera_i18n::Localizer;
use tessera_ui::preferences::chord::ChordMods;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::shortcuts::keycap_titles_on;
use tessera_ui::preferences::pages::state::Escape;
use tessera_ui::toolkit::component::{NodeKind, NodeState};
use tessera_ui::toolkit::drawn::{DrawnValues, TagValues};
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::Align;
use tessera_ui::toolkit::names::{Color, Text, Tint};
use tessera_ui::toolkit::recorder::{
    CaptureTransition, KeyCaptureTranslator, RawKeyStroke, ShortcutCaptureMachine,
};

use super::EscapeHook;
use super::chip::{PillLook, cap, pill};
use super::factory::AppKitFactory;
use super::helpers::tinted;
use super::native::Built;
use super::peer::AppKitPeer;
use crate::preferences::widgets::stack;
use crate::preferences::widgets::{self};
use tessera_ui_tables::macos::font_size;

mod display;

/// The recorder of one shortcut: the caps of its combination in one control that records the
/// next combination when it is pressed. The keys of a recording in flight stay in the control
/// and the combination goes to the state as one [`Edit::Text`]; a recording that
/// ends any other way changes nothing. The caps draw with the `chip` of the node's drawn
/// values  and the caption text scale.
pub(super) struct RecorderIvars {
    pub(super) events: EventSink,
    pub(super) id: NodeId,
    /// The stack of the caps on show.
    caps: Retained<NSStackView>,
    /// The language of the names of the keys the caps draw.
    localizer: Rc<Localizer>,
    /// The key caps the node declares, one title each; empty while none is set.
    keycaps: RefCell<Vec<String>>,
    /// What the caps say while the shortcut is off.
    off_text: RefCell<Option<String>>,
    /// What the button says in a row that shows the keys beside it.
    action: RefCell<Option<String>>,
    /// The drawn values of the push button an idle recorder with an action is.
    face: RefCell<Option<Rc<DrawnValues>>>,
    /// What VoiceOver reads for the caps: the command and its combination.
    spoken: RefCell<Option<String>>,
    /// What the caps say while it records: the text of the node.
    pub(super) prompt: RefCell<String>,
    /// The chip look of one cap, from the node's drawn values.
    pub(super) chip: RefCell<tessera_ui::toolkit::drawn::KeycapValues>,
    /// The pill an unset shortcut shows, from the node's drawn values.
    tag: Cell<TagValues>,
    /// The caption font of a cap, in points.
    pub(super) caption: f64,
    capture: RefCell<ShortcutCaptureMachine>,
    /// Escape while it records goes to the page, which answers what it drops.
    pub(super) escape: Option<EscapeHook>,
    /// The pins of the caps to the edges of the control, in the order top, bottom, leading and
    /// trailing: the control is as large as its caps and the room a recording's box asks.
    pins: RefCell<Vec<Retained<NSLayoutConstraint>>>,
    /// The box a recording draws around its prompt, from the node's drawn values: the padding
    /// above and below, left and right, the border width and the corner radius, in points.
    field: Cell<[f64; 4]>,
    /// The CSS weight of the prompt a recording shows.
    prompt_weight: Cell<u32>,
    /// The point size of the prompt, from the text role the node declares.
    prompt_size: Cell<f64>,
    /// The caps stand at the end of the control, as the node declares.
    end: Cell<bool>,
    /// The core records this row's command: the row shows the prompt and nothing else. The
    /// row is never a capture surface, so this never means its own machine runs.
    recording: Cell<bool>,
}

define_class!(
    // SAFETY: `NSButton` is subclassed on the main thread; the ivars are plain data and
    // closures that only report events, so `Drop` reaches no AppKit object.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    /// The Objective-C class name is part of the surface the conformance tests find the
    /// view by; renaming it needs the tests changed with it.
    #[name = "TesseraShortcutRecorder"]
    #[ivars = RecorderIvars]
    pub(super) struct Recorder;

    impl Recorder {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> Bool {
            Bool::YES
        }

        #[unsafe(method(drawFocusRingMask))]
        fn draw_focus_ring_mask(&self) {
            let radius = self.ivars().field.get()[3];
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(self.bounds(), radius, radius)
                .fill();
        }

        #[unsafe(method(focusRingMaskBounds))]
        fn focus_ring_mask_bounds(&self) -> CGRect {
            self.bounds()
        }

        // The caps pin its edges: it is as large as they are, never the room the row has left.
        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> CGSize {
            CGSize::new(-1.0, -1.0)
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            // SAFETY: `viewDidChangeEffectiveAppearance` is NSView's own method and takes no arguments.
            let _: () = unsafe { msg_send![super(self), viewDidChangeEffectiveAppearance] };
            self.paint();
        }

        // A recording is a box with a dashed outline in the accent, around its prompt.
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, dirty: CGRect) {
            // SAFETY: forwarding to `NSButton` keeps what it draws.
            let _: () = unsafe { msg_send![super(self), drawRect: dirty] };
            if !self.ivars().capture.borrow().is_active() {
                return;
            }
            let [_, _, border, radius] = self.ivars().field.get();
            let bounds = self.bounds();
            let rect = CGRect::new(
                CGPoint::new(bounds.origin.x + border / 2.0, bounds.origin.y + border / 2.0),
                CGSize::new(bounds.size.width - border, bounds.size.height - border),
            );
            let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, radius, radius);
            NSColor::controlBackgroundColor().setFill();
            path.fill();
            super::accent_color().setStroke();
            path.setLineWidth(border);
            let pattern = [4.0, 3.0];
            // SAFETY: `pattern` holds the two `CGFloat`s the count of 2 names and outlives the
            // call, which copies them.
            unsafe { path.setLineDash_count_phase(pattern.as_ptr(), 2, 0.0) };
            path.stroke();
        }

        #[unsafe(method(record:))]
        fn record(&self, _sender: &AnyObject) {
            if let Some(input) = ShortcutCaptureMachine::recorder_press(&self.ivars().id) {
                self.report(input);
            }
        }

        // Command chords reach the views before the menu bar and the key view loop.
        #[unsafe(method(performKeyEquivalent:))]
        fn key_equivalent(&self, event: &NSEvent) -> Bool {
            if !self.ivars().capture.borrow().is_active() {
                return Bool::NO;
            }
            self.recorded(event);
            Bool::YES
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            if self.ivars().capture.borrow().is_active() {
                self.recorded(event);
            } else {
                // SAFETY: forwarding to `NSButton` keeps Space pressing the button.
                unsafe {
                    let _: () = msg_send![super(self), keyDown: event];
                }
            }
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> Bool {
            // A recording that ends without a combination changes nothing here; the core hears
            // it left.
            let was_active = {
                let mut capture = self.ivars().capture.borrow_mut();
                let active = capture.is_active();
                capture.reset();
                active
            };
            if was_active {
                self.report(Edit::Toggle(false));
            }
            self.shown();
            // SAFETY: forwarding to `NSView` preserves its behavior.
            unsafe { msg_send![super(self), resignFirstResponder] }
        }
    }
);

impl Recorder {
    /// A recorder reporting the combinations it records to `events` as `id`.
    pub(super) fn new(
        mtm: MainThreadMarker,
        id: NodeId,
        events: EventSink,
        gap: f64,
        chip: tessera_ui::toolkit::drawn::KeycapValues,
        escape: Option<EscapeHook>,
        localizer: Rc<Localizer>,
    ) -> Retained<Self> {
        let caps = stack::stack(mtm, stack::Axis::Horizontal, gap);
        let this = Self::alloc(mtm).set_ivars(RecorderIvars {
            events,
            id,
            escape,
            localizer,
            caps: caps.clone(),
            keycaps: RefCell::default(),
            off_text: RefCell::default(),
            action: RefCell::default(),
            face: RefCell::default(),
            spoken: RefCell::default(),
            prompt: RefCell::default(),
            chip: RefCell::new(chip),
            tag: Cell::new(DrawnValues::DEFAULT.areas.tag),
            caption: font_size(Text::Caption),
            capture: RefCell::new(ShortcutCaptureMachine::new()),
            pins: RefCell::default(),
            field: Cell::new([0.0; 4]),
            prompt_weight: Cell::new(400),
            prompt_size: Cell::new(font_size(Text::Caption)),
            end: Cell::new(false),
            recording: Cell::new(false),
        });
        // SAFETY: `this` is a freshly allocated `NSButton` subclass.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        this.setBordered(false);
        this.setFocusRingType(NSFocusRingType::Default);
        // The caps are drawn views: the button is the one element VoiceOver reads.
        this.setAccessibilityElement(true);
        this.setTitle(&NSString::new());
        // SAFETY: the recorder is its own target and answers `record:`.
        unsafe {
            this.setTarget(Some(&this));
            this.setAction(Some(sel!(record:)));
        }
        this.addSubview(&caps);
        this.setTranslatesAutoresizingMaskIntoConstraints(false);
        let pins = vec![
            caps.topAnchor().constraintEqualToAnchor(&this.topAnchor()),
            caps.bottomAnchor()
                .constraintEqualToAnchor(&this.bottomAnchor()),
            caps.leadingAnchor()
                .constraintEqualToAnchor(&this.leadingAnchor()),
            caps.trailingAnchor()
                .constraintEqualToAnchor(&this.trailingAnchor()),
        ];
        pins[2].setPriority(NSLayoutPriorityRequired - 1.0);
        widgets::activate(&pins);
        // Caps that let go of the leading edge still keep the control as wide as they are.
        widgets::activate(&[caps
            .leadingAnchor()
            .constraintGreaterThanOrEqualToAnchor(&this.leadingAnchor())]);
        *this.ivars().pins.borrow_mut() = pins;
        this
    }

    /// Tells the core what the user did to this recorder.
    pub(super) fn report(&self, input: Edit) {
        (self.ivars().events)(UiEvent::Control {
            node: self.ivars().id.clone(),
            input,
        });
    }
}

/// Starts the capture machine of the recorder inside `view`: the field of the sheet the page
/// opened, whose recording the "Change" button started. Silent: the node declares the
/// recording already, so this sends nothing and moves no focus.
pub fn begin_capture(view: &NSView) -> bool {
    if let Some(recorder) = view.downcast_ref::<Recorder>() {
        recorder.ivars().capture.borrow_mut().begin();
        recorder.shown();
        return true;
    }
    view.subviews().iter().any(|inner| begin_capture(&inner))
}

/// Whether the recorder inside `view` is recording now.
#[must_use]
pub fn is_capturing(view: &NSView) -> bool {
    if let Some(recorder) = view.downcast_ref::<Recorder>() {
        return recorder.ivars().capture.borrow().is_active();
    }
    view.subviews().iter().any(|inner| is_capturing(&inner))
}

/// Translates an AppKit `NSEvent` into a neutral [`RawKeyStroke`].
struct AppKitKeyTranslator;

impl KeyCaptureTranslator<NSEvent> for AppKitKeyTranslator {
    fn translate(&self, event: &NSEvent) -> Option<RawKeyStroke> {
        let flags = event.modifierFlags();
        let mods = ChordMods {
            control: flags.contains(NSEventModifierFlags::Control),
            alt: flags.contains(NSEventModifierFlags::Option),
            shift: flags.contains(NSEventModifierFlags::Shift),
            super_key: flags.contains(NSEventModifierFlags::Command),
        };
        let key = crate::preferences::pages::shortcuts::chord_key(event.keyCode(), typed_of(event));
        Some(RawKeyStroke {
            key,
            mods,
            pressed: true,
        })
    }
}

/// The character the layout gives `event`'s key, ignoring modifiers.
fn typed_of(event: &NSEvent) -> Option<char> {
    event
        .charactersIgnoringModifiers()
        .and_then(|text| text.to_string().chars().next())
}

impl AppKitFactory {
    pub(super) fn realize_shortcut_recorder(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let recorder = Recorder::new(
            self.mtm,
            node.id.clone(),
            Rc::clone(&self.events),
            self.gap_of(node),
            node.drawn.keycap,
            self.escape.clone(),
            self.localizer
                .clone()
                .unwrap_or_else(|| Rc::new(Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE))),
        );
        self.peer(
            node,
            NodeKind::ShortcutRecorder,
            Built::view(Retained::into_super(recorder)),
        )
    }
}
