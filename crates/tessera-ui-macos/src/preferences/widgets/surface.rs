// SPDX-License-Identifier: GPL-3.0-or-later
//! The surfaces of macOS window: the page and card colors, the card and the
//! panel built on `NSBox`.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSBox, NSBoxType, NSColor, NSControl, NSEvent, NSEventModifierFlags,
    NSImageView, NSStackView, NSTextField, NSTitlePosition, NSView,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSObjectProtocol;
use tessera_ui::preferences::OrderArrow;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::EventSink;
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui::toolkit::id::NodeId;

use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_tables::macos::AppKitTable;

// The surfaces of macOS window (`--win` and `--card`) are
// read from the drawn values the caller hands in: the page behind everything, and the card
// (`.list`) that rises from it. The system colors do not give the pair: `controlBackgroundColor`
// is the darker of the two in the dark theme and the same white as the window in the light one.

/// The color behind the pages and the title bar.
pub fn page_color(drawn: &DrawnValues) -> Retained<NSColor> {
    let drawn = *drawn;
    crate::peers::dynamic_spec_color(move |dark| {
        let page = if dark {
            drawn.dark.page
        } else {
            drawn.light.page
        };
        page.expect("both schemes declare the page color")
    })
}

/// The fill of a card.
pub fn card_color(drawn: &DrawnValues) -> Retained<NSColor> {
    let drawn = *drawn;
    crate::peers::dynamic_spec_color(move |dark| {
        if dark {
            drawn.card.fill.dark
        } else {
            drawn.card.fill.light
        }
    })
}

/// The fill of an inset field (the search box of the sidebar): the field
/// which stands on the surface it is drawn on.
pub fn inset_color(drawn: &DrawnValues) -> Retained<NSColor> {
    let drawn = *drawn;
    crate::peers::dynamic_spec_color(move |dark| {
        if dark {
            drawn.dark.inset_fill
        } else {
            drawn.light.inset_fill
        }
    })
}

/// What a press on a card reports: the node of the card and where its events go.
#[derive(Clone)]
pub struct CardPress {
    /// Where the press goes, as the peer of the card reports it.
    pub events: EventSink,
    /// The node of the card.
    pub id: NodeId,
}

/// The state of a card: what a press on it reports.
#[derive(Default)]
struct CardIvars {
    press: RefCell<Option<CardPress>>,
}

define_class!(
    // SAFETY: NSBox is subclassed on the main thread; the ivars hold the node id and the sink
    // that reports events, which reach no AppKit object.
    #[unsafe(super(NSBox))]
    #[thread_kind = MainThreadOnly]
    /// The Objective-C class name is part of the surface the conformance tests find the
    /// view by; renaming it needs the tests changed with it.
    #[name = "TesseraPrefsCardView"]
    #[ivars = CardIvars]
    struct CardView;

    impl CardView {
        /// A press on the card: what the card says it does. The pointer, the keyboard and
        /// VoiceOver all come to it here.
        #[unsafe(method(performClick:))]
        fn perform_click(&self, _sender: Option<&AnyObject>) {
            let press = self.ivars().press.borrow().clone();
            if let Some(press) = press {
                (press.events)(UiEvent::Control {
                    node: press.id.clone(),
                    input: Edit::Press,
                });
            }
        }

        // A click on the card's own surface is a press on it; the controls inside keep theirs.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {
            if let Some(window) = self.window() {
                window.makeFirstResponder(Some(self));
            }
            let none: Option<&AnyObject> = None;
            // SAFETY: the press is the card's own action.
            unsafe {
                let _: () = msg_send![self, performClick: none];
            }
        }

        // The card takes the focus, so the keys that act on it reach it.
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> Bool {
            Bool::YES
        }

        // Space presses the card; the option and an arrow ask to move what the card shows.
        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let press = self.ivars().press.borrow().clone();
            let Some(press) = press else {
                return;
            };
            let key = event.keyCode();
            if let Some(arrow) = reorder_arrow(key, event.modifierFlags()) {
                (press.events)(UiEvent::Reorder {
                    node: press.id.clone(),
                    arrow,
                });
                return;
            }
            if key == 49 || key == 36 {
                // SAFETY: the press is the card's own action.
                let none: Option<&AnyObject> = None;
                // SAFETY: `performClick:` takes the sender, here none.
                unsafe {
                    let _: () = msg_send![self, performClick: none];
                }
                return;
            }
            // SAFETY: forwarding the same event to NSBox preserves its behavior.
            unsafe {
                let _: () = msg_send![super(self), keyDown: event];
            }
        }

        /// A click inside the card belongs to the card, except on a view inside the card that
        /// takes its own clicks. A point outside the card's frame is not the card's.
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, point: CGPoint) -> Option<&NSView> {
            // SAFETY: reading the view under the point on the main thread.
            let hit: Option<&NSView> = unsafe { msg_send![super(self), hitTest: point] };
            let me: &NSView = self;
            let hit = hit?;
            let mut at: *const NSView = hit;
            while !std::ptr::eq(at, me) {
                // SAFETY: the pointer is a live view under the card on the main thread.
                let view: &NSView = unsafe { &*at };
                if takes_click(view) {
                    return Some(if is_own_part(view, hit) { hit } else { view });
                }
                // SAFETY: reading the parent of a live view on the main thread.
                at = match unsafe { view.superview() } {
                    Some(parent) => Retained::as_ptr(&parent).cast(),
                    None => break,
                };
            }
            Some(me)
        }
    }
);

/// The move Option and an arrow key ask for: the Option key alone (not with Command, Control or
/// Shift) with Up (126) or Down (125). The arrow keys also carry the function and numeric-pad
/// flags, which are not modifiers the reader pressed.
pub fn reorder_arrow(key_code: u16, flags: NSEventModifierFlags) -> Option<OrderArrow> {
    use tessera_ui::preferences::chord::{ChordMods, NamedKey};
    use tessera_ui::toolkit::event::reorder::{DirectionalOrder, order_arrow};
    let pressed = flags
        & NSEventModifierFlags::DeviceIndependentFlagsMask
        & !(NSEventModifierFlags::Function | NSEventModifierFlags::NumericPad);
    let key = match key_code {
        126 => NamedKey::Up,
        125 => NamedKey::Down,
        _ => return None,
    };
    let mods = ChordMods {
        alt: pressed == NSEventModifierFlags::Option,
        ..ChordMods::default()
    };
    order_arrow(key, mods, DirectionalOrder::Vertical)
}

/// Whether a click on `view` is the view's own: a view that can be pressed takes it, and so does
/// a text the reader can select or edit. A label, a picture and the surface of a card are the
/// card's. A view that can be pressed answers `performClick:`: every `NSControl` does, and a row
/// answers it only while the reader picks it.
fn takes_click(view: &NSView) -> bool {
    if let Some(field) = view.downcast_ref::<NSTextField>() {
        return field.isEditable() || field.isSelectable();
    }
    view.respondsToSelector(sel!(performClick:))
}

/// Whether `hit`, a view inside `view`, is a part AppKit made for that control: a stepper and a
/// slider take the pointer in a view of their own, and do nothing with a click they get
/// themselves. A label, a picture or a stack is what a button of ours shows.
fn is_own_part(view: &NSView, hit: &NSView) -> bool {
    view.downcast_ref::<NSControl>().is_some()
        && hit.downcast_ref::<NSTextField>().is_none()
        && hit.downcast_ref::<NSImageView>().is_none()
        && hit.downcast_ref::<NSStackView>().is_none()
}

/// Configures a native custom NSBox with no inner margins, so callers pin children to its edges.
/// `fill` and `radius` are left as they are when `None`; `border` is a width and a color, and
/// `None` draws none.
pub(crate) fn style_surface(
    surface: &NSBox,
    fill: Option<&NSColor>,
    border: Option<(f64, &NSColor)>,
    radius: Option<f64>,
) {
    surface.setBoxType(NSBoxType::Custom);
    surface.setTitlePosition(NSTitlePosition::NoTitle);
    surface.setContentViewMargins(CGSize::ZERO);
    surface.setAccessibilityElement(false);
    if let Some(radius) = radius {
        surface.setCornerRadius(radius);
    }
    if let Some(fill) = fill {
        surface.setFillColor(fill);
    }
    match border {
        Some((width, color)) => {
            surface.setBorderWidth(width);
            surface.setBorderColor(color);
        }
        None => surface.setBorderWidth(0.0),
    }
    surface.setTranslatesAutoresizingMaskIntoConstraints(false);
}

/// The box of a field: the surface of `.window input`, an inset field.
pub fn field_box(mtm: MainThreadMarker, drawn: &DrawnValues) -> Retained<NSView> {
    let field = CardView::alloc(mtm).set_ivars(CardIvars::default());
    // SAFETY: `field` is a freshly allocated NSBox subclass.
    let field: Retained<CardView> = unsafe { msg_send![super(field), initWithFrame: CGRect::ZERO] };
    style_surface(
        &field,
        Some(&inset_color(drawn)),
        Some((
            f64::from(AppKitTable.metric(Measure::Hairline)),
            &NSColor::separatorColor(),
        )),
        Some(f64::from(drawn.control_radius)),
    );
    Retained::into_super(Retained::into_super(field))
}

/// A rounded semantic surface with the system separator as its border.
pub fn card(mtm: MainThreadMarker, drawn: &DrawnValues) -> Retained<NSView> {
    let card = card_view(mtm, drawn);
    Retained::into_super(Retained::into_super(card))
}

/// The card of a node that reports a press on itself, as the tree says it does.
pub fn pressable_card(
    mtm: MainThreadMarker,
    press: CardPress,
    drawn: &DrawnValues,
) -> Retained<NSView> {
    let card = card_view(mtm, drawn);
    *card.ivars().press.borrow_mut() = Some(press);
    Retained::into_super(Retained::into_super(card))
}

/// The native card: the box card is.
fn card_view(mtm: MainThreadMarker, drawn: &DrawnValues) -> Retained<CardView> {
    let this = CardView::alloc(mtm).set_ivars(CardIvars::default());
    // SAFETY: `this` is a freshly allocated NSBox subclass.
    let card: Retained<CardView> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
    style_surface(
        &card,
        Some(&card_color(drawn)),
        Some((
            f64::from(AppKitTable.metric(Measure::Hairline)),
            &NSColor::separatorColor(),
        )),
        Some(f64::from(AppKitTable.metric(Measure::CardRadius))),
    );
    card
}

#[test]
fn option_reorders_with_native_arrow_flags_but_not_with_shift() {
    use NSEventModifierFlags as Flags;
    let arrow = Flags::Option | Flags::Function | Flags::NumericPad;
    assert_eq!(reorder_arrow(126, arrow), Some(OrderArrow::Up));
    assert_eq!(reorder_arrow(125, arrow), Some(OrderArrow::Down));
    assert_eq!(reorder_arrow(125, arrow | Flags::Shift), None);
    assert_eq!(reorder_arrow(123, arrow), None);
}
