// SPDX-License-Identifier: GPL-3.0-or-later
//! The search box of the preferences window: the system search cell, the text box that
//! reports each edit and the rounded surface around them.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSBox, NSColor, NSEvent, NSFont, NSLayoutConstraintOrientation, NSSearchField,
    NSSearchFieldCell, NSText, NSTextField, NSView,
};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSInteger, NSString};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Measure, Spacing};

use super::surface::style_surface;
use super::{
    Field, FieldIvars, PrefsFieldDelegate, SearchKeys, Wired, activate, field_box, line_label,
    set_accessibility_label,
};
use crate::peers::EscapeHook;
use tessera_ui::toolkit::names::Text;
use tessera_ui_tables::macos::AppKitTable;

/// An inset of the search box, by its name in the table.
fn pad(name: Spacing) -> f64 {
    f64::from(AppKitTable.spacing(name))
}

/// A text box that reports each edit, without changing commit-only fields. Escape in it goes to
/// `escape`, the core's answer, when the page has one.
pub fn search_field(
    mtm: MainThreadMarker,
    placeholder: &str,
    escape: Option<EscapeHook>,
    on_change: impl Fn(&str) + 'static,
) -> Field {
    let control = NSTextField::textFieldWithString(&NSString::from_str(""), mtm);
    control.setBezeled(true);
    control.setDrawsBackground(true);
    watch(mtm, control, placeholder, None, escape, on_change)
}

define_class!(
    // SAFETY: `NSSearchFieldCell` is subclassed on the main thread with no additional state.
    #[unsafe(super(NSSearchFieldCell))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPrefsSearchFieldCell"]
    struct SearchCell;

    // The field has no bezel (the card around it is the surface) and AppKit then gives the field
    // editor the whole field, so the text it draws sits over the magnifier. Both entry points
    // of the editor get the rectangle between the magnifier and the clear button instead.
    impl SearchCell {
        // A filter without its magnifier (the button cell taken away) would start its text at
        // the bezel; pads it as any field (`padding: 5px 9px`). The cell draws the
        // placeholder and the text at rest in this rectangle too, so they start where typing does.
        #[unsafe(method(searchTextRectForBounds:))]
        fn search_text_rect(&self, bounds: CGRect) -> CGRect {
            // SAFETY: forwarding AppKit's request to `NSSearchFieldCell`.
            let mut text: CGRect =
                unsafe { msg_send![super(self), searchTextRectForBounds: bounds] };
            if self.searchButtonCell().is_none() {
                let inset = (bounds.origin.x + pad(Spacing::TextInset) - text.origin.x).max(0.0);
                text.origin.x += inset;
                text.size.width = (text.size.width - inset).max(0.0);
            }
            text
        }

        // Drawing through the cell keeps the placeholder in `searchTextRectForBounds:`; without
        // this override AppKit draws the field itself, from the bezel.
        #[unsafe(method(drawInteriorWithFrame:inView:))]
        fn draw_interior(&self, frame: CGRect, view: &NSView) {
            // SAFETY: forwarding AppKit's request to `NSSearchFieldCell` unchanged.
            let _: () = unsafe { msg_send![super(self), drawInteriorWithFrame: frame, inView: view] };
        }

        #[unsafe(method(selectWithFrame:inView:editor:delegate:start:length:))]
        fn select_with_frame(
            &self,
            frame: CGRect,
            view: &NSView,
            editor: &NSText,
            delegate: Option<&AnyObject>,
            start: NSInteger,
            length: NSInteger,
        ) {
            let text = self.searchTextRectForBounds(frame);
            // SAFETY: forwarding AppKit's request to `NSSearchFieldCell` with the narrowed frame.
            let _: () = unsafe {
                msg_send![super(self), selectWithFrame: text, inView: view, editor: editor, delegate: delegate, start: start, length: length]
            };
        }

        #[unsafe(method(editWithFrame:inView:editor:delegate:event:))]
        fn edit_with_frame(
            &self,
            frame: CGRect,
            view: &NSView,
            editor: &NSText,
            delegate: Option<&AnyObject>,
            event: Option<&NSEvent>,
        ) {
            let text = self.searchTextRectForBounds(frame);
            // SAFETY: forwarding AppKit's request to `NSSearchFieldCell` with the narrowed frame.
            let _: () = unsafe {
                msg_send![super(self), editWithFrame: text, inView: view, editor: editor, delegate: delegate, event: event]
            };
        }
    }
);

/// [`search_field`] as the system search field, with its magnifier and clear button, that
/// also reports Return, the down arrow and Escape.
fn native_search_field(
    mtm: MainThreadMarker,
    placeholder: &str,
    keys: Option<SearchKeys>,
    escape: Option<EscapeHook>,
    on_change: impl Fn(&str) + 'static,
) -> Field {
    let control = NSSearchField::new(mtm);
    let cell = SearchCell::alloc(mtm).set_ivars(());
    // SAFETY: `cell` is a freshly allocated cell; `initTextCell:` is its designated initializer.
    let cell: Retained<SearchCell> =
        unsafe { msg_send![super(cell), initTextCell: &*NSString::from_str("")] };
    // The system's own search cell starts editable, scrollable and in its bezel and font; a
    // bare cell does not, and without scrolling the field asks for its text's width and no
    // longer fills its line.
    cell.setEditable(true);
    cell.setSelectable(true);
    cell.setScrollable(true);
    if let Some(system) = control.cell() {
        cell.setBezeled(system.isBezeled());
        cell.setFont(system.font().as_deref());
    }
    control.setCell(Some(&cell));
    let control = Retained::into_super(control);
    watch(mtm, control, placeholder, keys, escape, on_change)
}

fn watch(
    mtm: MainThreadMarker,
    control: Retained<NSTextField>,
    placeholder: &str,
    keys: Option<SearchKeys>,
    escape: Option<EscapeHook>,
    on_change: impl Fn(&str) + 'static,
) -> Field {
    let this = PrefsFieldDelegate::alloc(mtm).set_ivars(FieldIvars {
        on_commit: Box::new(on_change),
        on_change: true,
        keys,
        escape,
    });
    // SAFETY: `this` is a freshly allocated NSObject subclass.
    let delegate: Retained<PrefsFieldDelegate> = unsafe { msg_send![super(this), init] };
    control.setPlaceholderString(Some(&NSString::from_str(placeholder)));
    set_accessibility_label(&*control, placeholder);
    // SAFETY: the retained delegate implements NSTextFieldDelegate.
    unsafe { control.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
    Wired {
        control,
        _handler: delegate,
    }
}

/// A search box: a rounded surface with a magnifier and a text box that reports each edit.
pub struct SearchBox {
    field: Field,
    container: Retained<NSView>,
    hint: Option<Retained<NSView>>,
}

impl SearchBox {
    /// The surface to place.
    pub fn view(&self) -> &NSView {
        &self.container
    }

    /// The text box inside.
    pub fn field(&self) -> &NSTextField {
        self.field.view()
    }

    /// Shows or hides the shortcut hint at the trailing end; the caller says which. A box
    /// drawn without a hint has nothing to show.
    pub fn set_hint_visible(&self, visible: bool) {
        if let Some(hint) = &self.hint {
            hint.setHidden(!visible);
        }
    }
}

/// The system search field as the text box of a page: it reports each edit, and its clear
/// mark reports the empty text. The text it shows is the page's (`apply` sets it).
pub fn native_search(
    mtm: MainThreadMarker,
    placeholder: &str,
    escape: Option<EscapeHook>,
    on_change: impl Fn(&str) + 'static,
) -> Field {
    // The search cell keeps the text clear of the magnifier, or inset as any field without it.
    let field = native_search_field(mtm, placeholder, None, escape, on_change);
    // SAFETY: the delegate is held next to the field by the `Wired` it is returned in, and
    // answers `reportText:` (the action of the field).
    unsafe {
        field.control.setTarget(Some(&field._handler));
        field.control.setAction(Some(sel!(reportText:)));
    }
    field
}

/// A search box over a native search field, with `hint` (the key that focuses it) at its trailing end, inside the box.
pub fn search_box_hinted(
    mtm: MainThreadMarker,
    placeholder: &str,
    hint: Option<&str>,
    keys: Option<SearchKeys>,
    escape: Option<EscapeHook>,
    on_change: impl Fn(&str) + 'static,
    drawn: DrawnValues,
) -> SearchBox {
    let field = native_search_field(mtm, placeholder, keys, escape, on_change);
    let text = field.view();
    // The container draws the surface; the field brings the magnifier and the clear button.
    text.setBezeled(false);
    text.setDrawsBackground(false);
    text.setFont(Some(&NSFont::systemFontOfSize(
        tessera_ui_tables::macos::font_size(Text::Body),
    )));
    // Search box is a field (`.window input`): the fill of an inset field,
    // not the fill of a card.
    let container = field_box(mtm, &drawn);
    text.setTranslatesAutoresizingMaskIntoConstraints(false);
    container.addSubview(text);
    activate(&[
        container
            .heightAnchor()
            .constraintEqualToConstant(f64::from(AppKitTable.metric(Measure::SearchHeight))),
        text.leadingAnchor()
            .constraintEqualToAnchor_constant(&container.leadingAnchor(), pad(Spacing::Symbol)),
        text.centerYAnchor()
            .constraintEqualToAnchor(&container.centerYAnchor()),
    ]);
    let mut shown = None;
    if let Some(hint) = hint {
        // The key cap (`.sidebar kbd`): its size, its padding and its border.
        let cap = drawn.sidebar_keycap;
        let key = line_label(
            mtm,
            hint,
            tessera_ui_tables::macos::font_size_percent(cap.text_percent),
        );
        key.setTextColor(Some(&crate::peers::system_color(cap.ink)));
        // A decoration: Command-K works from the window's key equivalent, and VoiceOver would
        // read the glyphs as a stray text beside the field.
        key.setAccessibilityElement(false);
        key.setTranslatesAutoresizingMaskIntoConstraints(false);
        key.setContentHuggingPriority_forOrientation(
            751.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        // The key is never cut: the text beside it gives way.
        key.setContentCompressionResistancePriority_forOrientation(
            751.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        // The key sits in a bordered keycap.
        let badge = NSBox::initWithFrame(NSBox::alloc(mtm), CGRect::ZERO);
        style_surface(
            &badge,
            Some(&crate::peers::key_fill()),
            Some((
                f64::from(cap.shape.border_width),
                &NSColor::separatorColor(),
            )),
            Some(f64::from(cap.shape.radius)),
        );
        badge.addSubview(&key);
        // The border of the key cap is drawn inside its frame, so it counts with the padding.
        let inline = f64::from(cap.shape.padding_inline) + f64::from(cap.shape.border_width);
        let block = f64::from(cap.shape.padding_block) + f64::from(cap.shape.border_width);
        activate(&[
            key.leadingAnchor()
                .constraintEqualToAnchor_constant(&badge.leadingAnchor(), inline),
            badge
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&key.trailingAnchor(), inline),
            key.centerYAnchor()
                .constraintEqualToAnchor(&badge.centerYAnchor()),
            badge
                .heightAnchor()
                .constraintEqualToAnchor_constant(&key.heightAnchor(), 2.0 * block),
        ]);
        container.addSubview(&badge);
        activate(&[
            badge.trailingAnchor().constraintEqualToAnchor_constant(
                &container.trailingAnchor(),
                -f64::from(tessera_ui_tables::macos::SEARCH_HINT_INSET),
            ),
            badge
                .centerYAnchor()
                .constraintEqualToAnchor(&container.centerYAnchor()),
            text.trailingAnchor()
                .constraintEqualToAnchor_constant(&badge.leadingAnchor(), -pad(Spacing::Symbol)),
        ]);
        shown = Some(Retained::into_super(badge));
    } else {
        text.trailingAnchor()
            .constraintEqualToAnchor_constant(
                &container.trailingAnchor(),
                -f64::from(AppKitTable.spacing(Spacing::Related)),
            )
            .setActive(true);
    }
    SearchBox {
        field,
        container,
        hint: shown,
    }
}
