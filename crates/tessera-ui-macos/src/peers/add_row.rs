// SPDX-License-Identifier: GPL-3.0-or-later
//! The row that adds an item to the list above it: a line of text in the accent colour, led by
//! its symbol, padded as the node's drawn values say.

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSImageView, NSLayoutConstraintOrientation, NSStackView, NSTextField,
};
use objc2_core_foundation::{CGRect, CGSize};
use objc2_foundation::{NSEdgeInsets, NSString};
use tessera_ui::toolkit::component::Symbol;
use tessera_ui::toolkit::drawn::LayoutsValues;
use tessera_ui::toolkit::names::{Color, Text};

use super::controls::{sf_symbol, system_symbol};
use crate::preferences::widgets::stack;
use crate::preferences::widgets::{self};
use tessera_ui_tables::macos::font_size;
/// The parts of the line the button holds.
pub(super) struct AddRowIvars {
    line: Retained<NSStackView>,
    glyph: Retained<NSImageView>,
    label: Retained<NSTextField>,
}

define_class!(
    // SAFETY: `NSButton` is subclassed on the main thread; the ivars are views of the button
    // itself, which `Drop` only releases.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraAddRowButton"]
    #[ivars = AddRowIvars]
    pub(super) struct AddRowButton;

    impl AddRowButton {
        // The size comes from the padded line the button holds, not from a title of its own.
        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> CGSize {
            CGSize::new(-1.0, -1.0)
        }
    }
);

impl AddRowButton {
    /// A row with no text yet: the line of the symbol and the words, pinned inside the button.
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let glyph = NSImageView::new(mtm);
        glyph.setAccessibilityElement(false);
        let label = NSTextField::labelWithString(&NSString::new(), mtm);
        label.setAccessibilityElement(false);
        let line = stack::stack(mtm, stack::Axis::Horizontal, 0.0);
        line.addArrangedSubview(&glyph);
        line.addArrangedSubview(&label);
        // A stack holds its edge insets across its axis at its hugging priority (750 by
        // default): a narrow list that hugs its rows squeezed the padding away (31 pt for 38).
        line.setHuggingPriority_forOrientation(999.0, NSLayoutConstraintOrientation::Vertical);
        let this = Self::alloc(mtm).set_ivars(AddRowIvars {
            line: line.clone(),
            glyph,
            label,
        });
        // SAFETY: `this` is a freshly allocated `NSButton` subclass.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        this.setBordered(false);
        this.setTitle(&NSString::new());
        this.setTranslatesAutoresizingMaskIntoConstraints(false);
        widgets::pad_content(&this, &line, 0.0, 0.0);
        this.paint_accent();
        this
    }

    /// Paints the symbol and the words in the accent the core holds in force now: each update
    /// of the row repaints them, so a changed accent reaches an open row.
    fn paint_accent(&self) {
        let accent = super::helpers::system_color(Color::Accent);
        let ivars = self.ivars();
        ivars.glyph.setContentTintColor(Some(&accent));
        ivars.label.setTextColor(Some(&accent));
    }

    /// Shows `text`: the line draws it, and a screen reader reads it as the name of the button.
    pub(super) fn show(&self, text: &NSString) {
        super::text::show_text(&self.ivars().label, text);
        self.setAccessibilityLabel(Some(text));
    }

    /// Draws the row as `values` say: the room around the line and between its symbol and its
    /// words, with `symbol` before the words. The `text` comes from the node (no control readback).
    pub(super) fn style(&self, values: &LayoutsValues, symbol: Option<Symbol>, text: &NSString) {
        let ivars = self.ivars();
        ivars.label.setFont(Some(&widgets::weighted_font(
            font_size(Text::Body),
            values.add_text_weight.css().into(),
        )));
        // The text keeps the colour it was set in, so the accent comes first.
        self.paint_accent();
        // The words stand in the line of their text role, as 1.45 line does.
        super::text::show_text(&ivars.label, text);
        ivars.line.setEdgeInsets(NSEdgeInsets {
            top: f64::from(values.add_padding_block),
            left: f64::from(values.add_padding_inline),
            bottom: f64::from(values.add_padding_block),
            right: f64::from(values.add_padding_inline),
        });
        ivars.line.setSpacing(f64::from(values.add_gap));
        let name = symbol.and_then(sf_symbol);
        ivars
            .glyph
            .setImage(name.and_then(system_symbol).as_deref());
        ivars.glyph.setHidden(name.is_none());
    }
}
