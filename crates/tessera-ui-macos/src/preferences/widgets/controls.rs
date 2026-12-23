// SPDX-License-Identifier: GPL-3.0-or-later
//! Labels, headings, buttons, switches, pop-ups and text boxes, each wired to a Rust
//! closure: the target/action class [`PrefsAction`] and the text field delegate
//! [`PrefsFieldDelegate`], kept alive next to their control by [`Wired`].

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{
    AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class,
    msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityHeadingLevelAttribute, NSAccessibilityHeadingRole, NSButton,
    NSCellImagePosition, NSColor, NSControlSize, NSControlStateValueOff, NSControlStateValueOn,
    NSControlTextEditingDelegate, NSEventModifierFlags, NSFont, NSImage, NSLayoutConstraint,
    NSLayoutConstraintOrientation, NSLayoutPriorityRequired, NSLayoutPriorityWindowSizeStayPut,
    NSMenuItem, NSPopUpButton, NSSwitch, NSTextField, NSTextFieldCell, NSTextFieldDelegate, NSView,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSArray, NSData, NSInteger, NSNotification, NSNumber, NSObject, NSObjectProtocol, NSString,
};

use crate::peers::EscapeHook;
use tessera_ui::preferences::pages::state::Escape;
use tessera_ui::toolkit::layout::{SizeRule, TranslationTable, Weight};
use tessera_ui::toolkit::names::{Spacing, Text};
use tessera_ui_tables::macos::{AppKitTable, font_size};

mod field;
mod popup;
pub use field::*;
pub use popup::*;

/// The system font at `size` in the weight of CSS `weight` (500 = medium, 600 = semibold).
pub fn weighted_font(size: f64, weight: u32) -> Retained<NSFont> {
    NSFont::systemFontOfSize_weight(size, tessera_ui_tables::macos::font_weight_scale(weight))
}

pub struct ActionIvars {
    run: Box<dyn Fn()>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements; `PrefsAction` adds only an ivar
    // and no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPrefsAction"]
    #[ivars = ActionIvars]
    pub struct PrefsAction;

    // SAFETY: `NSObjectProtocol` has no extra requirements.
    unsafe impl NSObjectProtocol for PrefsAction {}

    impl PrefsAction {
        // The single action selector of every button, checkbox and pop-up built here.
        #[unsafe(method(perform:))]
        fn perform(&self, _sender: Option<&AnyObject>) {
            (self.ivars().run)();
        }
    }
);

/// A push button or a checkbox, with its target.
pub type Button = Wired<NSButton, PrefsAction>;
/// A pop-up, with its target.
pub type Popup = Wired<NSPopUpButton, PrefsAction>;
/// An editable text box, with its delegate.
pub type Field = Wired<NSTextField, PrefsFieldDelegate>;

pub(crate) fn action(mtm: MainThreadMarker, run: impl Fn() + 'static) -> Retained<PrefsAction> {
    let this = PrefsAction::alloc(mtm).set_ivars(ActionIvars { run: Box::new(run) });
    // SAFETY: `NSObject`'s `init` is valid for a freshly allocated subclass instance.
    unsafe { msg_send![super(this), init] }
}

/// A line of text keeps its height over the 750 padding of the stacks around it: a row gives
/// way before its text is cut.
fn squeeze_last(label: &NSTextField) {
    label.setContentCompressionResistancePriority_forOrientation(
        760.0,
        objc2_app_kit::NSLayoutConstraintOrientation::Vertical,
    );
}

/// A wrapping label; `bold` is the heading weight.
pub fn label(mtm: MainThreadMarker, text: &str, bold: bool) -> Retained<NSTextField> {
    let label = NSTextField::wrappingLabelWithString(&NSString::from_str(text), mtm);
    label.setSelectable(false);
    squeeze_last(&label);
    if bold {
        label.setFont(Some(&NSFont::boldSystemFontOfSize(font_size(Text::Body))));
    }
    label
}

define_class!(
    // SAFETY: `NSTextFieldCell` has no subclassing requirements; `HeadingCell` adds no ivar
    // and no `Drop`, and both overrides keep the informal protocol's signatures.
    #[unsafe(super(NSTextFieldCell))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraHeadingCell"]
    struct HeadingCell;

    // The cell, not the field, is the label's accessibility element, and only this old
    // attribute API reports `AXHeadingLevel` (the field answers -25205). AppKit allocates the
    // cell itself through `+cellClass`, so the level lives in the cell's `tag`, not an ivar.
    impl HeadingCell {
        #[unsafe(method_id(accessibilityAttributeValue:))]
        fn attribute_value(&self, name: &NSString) -> Option<Retained<AnyObject>> {
            // SAFETY: an immutable AppKit string constant.
            if name == unsafe { NSAccessibilityHeadingLevelAttribute } {
                Some(NSNumber::new_isize(self.tag()).into())
            } else {
                // SAFETY: forwards the same message to `NSTextFieldCell`.
                unsafe { msg_send![super(self), accessibilityAttributeValue: name] }
            }
        }

        #[unsafe(method_id(accessibilityAttributeNames))]
        fn attribute_names(&self) -> Retained<NSArray<NSString>> {
            // SAFETY: forwards the same message to `NSTextFieldCell`, which returns the names.
            let names: Retained<NSArray<NSString>> =
                unsafe { msg_send![super(self), accessibilityAttributeNames] };
            // SAFETY: an immutable AppKit string constant.
            names.arrayByAddingObject(unsafe { NSAccessibilityHeadingLevelAttribute })
        }
    }
);

define_class!(
    // SAFETY: `NSTextField` has no subclassing requirements; `HeadingField` adds no ivar and
    // no `Drop`, and only names the class of its cell.
    #[unsafe(super(NSTextField))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraHeadingField"]
    struct HeadingField;

    impl HeadingField {
        #[unsafe(method(cellClass))]
        fn cell_class() -> &'static AnyClass {
            HeadingCell::class()
        }
    }
);

/// A wrapping heading at `size` in `weight` that VoiceOver lists in its Headings rotor at
/// `level` (WCAG 1.3.1, 2.4.6).
pub fn heading_with_level(
    _mtm: MainThreadMarker,
    text: &str,
    size: f64,
    level: NSInteger,
    weight: Weight,
) -> Retained<NSTextField> {
    // SAFETY: the class factory sent to the subclass builds a `HeadingField`, whose
    // `+cellClass` makes its cell a `HeadingCell`.
    let field: Retained<HeadingField> = unsafe {
        msg_send![HeadingField::class(), wrappingLabelWithString: &*NSString::from_str(text)]
    };
    let field = Retained::into_super(field);
    field.setSelectable(false);
    squeeze_last(&field);
    field.setFont(Some(&weighted_font(size, u32::from(weight.css()))));
    // SAFETY: an immutable AppKit string constant.
    field.setAccessibilityRole(Some(unsafe { NSAccessibilityHeadingRole }));
    if let Some(cell) = field.cell() {
        cell.setTag(level);
    }
    field
}

/// A wrapping description in the system secondary label color.
pub fn secondary_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let text = label(mtm, text, false);
    text.setTextColor(Some(&NSColor::secondaryLabelColor()));
    text
}

/// The small secondary line under the title of a row.
pub fn help_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let text = secondary_label(mtm, text);
    text.setFont(Some(&NSFont::systemFontOfSize(font_size(Text::Caption))));
    text
}

/// A push button that runs `run` when pressed.
pub fn push_button(mtm: MainThreadMarker, title: &str, run: impl Fn() + 'static) -> Button {
    let handler = action(mtm, run);
    // SAFETY: `perform:` exists on `PrefsAction`, which the returned `Wired` keeps alive for
    // as long as the button.
    let control = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(title),
            Some(AsRef::<AnyObject>::as_ref(&handler)),
            Some(sel!(perform:)),
            mtm,
        )
    };
    Wired {
        control,
        _handler: handler,
    }
}

/// A template for the control to tint, from the system or the registered SVG.
pub(crate) fn system_symbol(name: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)
        .or_else(|| {
            let icon = tessera_ui::extension::registered_icons().icon(name)?;
            let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(icon.svg))?;
            image.setTemplate(true);
            Some(image)
        })
}

/// `control` with the SF Symbol `name` before its title, a few points apart (the symbol's own
/// image hugs the title; leaves about 8 pt).
pub fn symbol_before_title(control: &NSButton, name: &str) {
    let symbol = system_symbol(name);
    control.setImage(symbol.map(|symbol| gapped(&symbol)).as_deref());
    control.setImagePosition(NSCellImagePosition::ImageLeft);
}

/// `symbol` drawn in a canvas `Spacing::Symbol` wider on the trailing side; still a template, so
/// the button tints it.
fn gapped(symbol: &NSImage) -> Retained<NSImage> {
    let size = symbol.size();
    let drawn = symbol.retain();
    let draw = RcBlock::new(move |bounds: CGRect| {
        drawn.drawInRect(CGRect::new(CGPoint::new(0.0, 0.0), size));
        let _ = bounds;
        Bool::YES
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(
        CGSize::new(
            size.width + f64::from(AppKitTable.spacing(Spacing::Symbol)),
            size.height,
        ),
        false,
        &draw,
    );
    image.setTemplate(true);
    image
}

/// A one-line label (it does not wrap) in the system font at `size`.
pub fn line_label(mtm: MainThreadMarker, text: &str, size: f64) -> Retained<NSTextField> {
    let line = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    line.setFont(Some(&NSFont::systemFontOfSize(size)));
    line
}

/// A native switch, with its target.
pub type Toggle = Wired<NSSwitch, PrefsAction>;

/// A switch that runs `run` when flipped.
pub fn toggle(mtm: MainThreadMarker, on: bool, run: impl Fn() + 'static) -> Toggle {
    let handler = action(mtm, run);
    let control = NSSwitch::new(mtm);
    // Switch is 36x20; the regular one is 38x22 plus the room AppKit gives it.
    control.setControlSize(NSControlSize::Small);
    // SAFETY: as in [`push_button`].
    unsafe {
        control.setTarget(Some(AsRef::<AnyObject>::as_ref(&handler)));
        control.setAction(Some(sel!(perform:)));
    }
    set_toggled(&control, on);
    Wired {
        control,
        _handler: handler,
    }
}

/// Shows a switch on or off.
pub fn set_toggled(switch: &NSSwitch, on: bool) {
    switch.setState(if on {
        NSControlStateValueOn
    } else {
        NSControlStateValueOff
    });
}

/// Lets a pop-up or segmented control shrink to its container. The system draws them in a
/// subview that asks for the full width of every item at priority 750, above what keeps a
/// window from growing, and the control's own compression resistance does not reach it.
pub(crate) fn release_hosted_width(control: &NSView) {
    for inner in control.subviews() {
        inner.setContentCompressionResistancePriority_forOrientation(
            1.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
    }
}

/// An invisible button that runs `run` on Command plus `key`; it has to be in the
/// window's view tree to answer.
pub fn shortcut_button(mtm: MainThreadMarker, key: &str, run: impl Fn() + 'static) -> Button {
    let button = push_button(mtm, "", run);
    button.view().setBordered(false);
    button.view().setTransparent(true);
    button.view().setKeyEquivalent(&NSString::from_str(key));
    button
        .view()
        .setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
    button.view().setFrameSize(CGSize::new(1.0, 1.0));
    button.view().setAccessibilityElement(false);
    button
}

/// Shows `text` in a label or text box.
pub fn set_text(control: &NSTextField, text: &str) {
    control.setStringValue(&NSString::from_str(text));
}
