// SPDX-License-Identifier: GPL-3.0-or-later
//! The chip button and its drawn look.

use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAppearanceCustomization, NSBox, NSBoxType, NSButton, NSColor, NSFont,
    NSLayoutConstraint, NSLayoutConstraintOrientation, NSLayoutPriorityRequired, NSStackView,
    NSTextField, NSView, NSWindowOrderingMode,
};
use objc2_core_foundation::{CGRect, CGSize};
use objc2_foundation::{NSEdgeInsets, NSMutableAttributedString, NSRange, NSString};
use tessera_ui::toolkit::component::{Level, NodeKind};
use tessera_ui::toolkit::drawn::{DrawnValues, NavBadgeValues, SchemeValues, TagValues};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{ColorSpec, Text, Tint};

use super::factory::AppKitFactory;
use super::helpers::{system_color, tinted};
use super::peer::AppKitPeer;
use crate::preferences::widgets::stack;
use crate::preferences::widgets::{self};
use tessera_ui_tables::macos::{
    font_size, font_size_percent, font_weight_scale, line_height_percent,
};

pub(super) struct ChipIvars {
    /// The title of the chip: its own wrapping label, because the title field of an
    /// `NSButton` keeps its natural width inside the button and cannot wrap.
    pub(super) label: Retained<NSTextField>,
    /// The padding around the label: top, bottom, leading and trailing, from the node's drawn
    /// values.
    pub(super) padding: RefCell<Vec<Retained<NSLayoutConstraint>>>,
    /// The label is never narrower than its longest word: a title wraps between words only.
    word: Retained<NSLayoutConstraint>,
    /// The width of the title on one line, and the inline padding, in points: the width the
    /// chip asks for before a row squeezes it.
    natural: Cell<f64>,
    inline: Cell<f64>,
    /// The fill of a chip that is on, as its node declares it; `None` while it is off.
    on: Cell<Option<Tint>>,
}

define_class!(
    // SAFETY: `NSButton` is subclassed on the main thread; the ivars are views and
    // constraints of the chip itself, which `Drop` only releases.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraChipButton"]
    #[ivars = ChipIvars]
    pub(super) struct ChipButton;

    impl ChipButton {
        // The chip asks for its title on one line between its padding; a row that has less
        // room squeezes it, and the title wraps by word. The height follows the lines.
        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> CGSize {
            let ivars = self.ivars();
            CGSize::new(ivars.natural.get() + 2.0 * ivars.inline.get(), -1.0)
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            // SAFETY: NSView's own method, no arguments.
            let _: () = unsafe { msg_send![super(self), viewDidChangeEffectiveAppearance] };
            self.paint();
        }
    }
);

impl ChipButton {
    /// A chip that stays pressed once it is pressed, until it is pressed again.
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let label = widgets::label(mtm, "", false);
        let word = label
            .widthAnchor()
            .constraintGreaterThanOrEqualToConstant(0.0);
        let this = Self::alloc(mtm).set_ivars(ChipIvars {
            label: label.clone(),
            padding: RefCell::default(),
            word: word.clone(),
            natural: Cell::new(0.0),
            inline: Cell::new(0.0),
            on: Cell::new(None),
        });
        // SAFETY: `this` is a freshly allocated `NSButton` subclass.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        // SAFETY: `setButtonType:` takes an NSButtonType; 1 is `NSButtonTypePushOnPushOff`.
        unsafe {
            let _: () = msg_send![&*this, setButtonType: 1_usize];
        }
        this.setBordered(false);
        this.setWantsLayer(true);
        this.setTranslatesAutoresizingMaskIntoConstraints(false);
        this.setTitle(&NSString::new());
        label.setTranslatesAutoresizingMaskIntoConstraints(false);
        // The chip is the one element VoiceOver reads; its label only draws the text.
        label.setAccessibilityElement(false);
        this.addSubview(&label);
        let padding = vec![
            label.topAnchor().constraintEqualToAnchor(&this.topAnchor()),
            label
                .bottomAnchor()
                .constraintEqualToAnchor(&this.bottomAnchor()),
            label
                .leadingAnchor()
                .constraintEqualToAnchor(&this.leadingAnchor()),
            label
                .trailingAnchor()
                .constraintEqualToAnchor(&this.trailingAnchor()),
        ];
        widgets::activate(&padding);
        widgets::activate(&[word]);
        *this.ivars().padding.borrow_mut() = padding;
        this
    }

    /// Shows `text`: the chip draws it in its label, and a screen reader reads it as the
    /// chip's name.
    pub(super) fn show(&self, text: &NSString) {
        let ivars = self.ivars();
        ivars.label.setStringValue(text);
        self.setAccessibilityLabel(Some(text));
        let mtm = MainThreadMarker::from(self);
        let font = ivars.label.font();
        let width = |words: &str| {
            let line = NSTextField::labelWithString(&NSString::from_str(words), mtm);
            line.setFont(font.as_deref());
            line.intrinsicContentSize().width
        };
        ivars.natural.set(width(&text.to_string()));
        ivars.word.setConstant(
            text.to_string()
                .split_whitespace()
                .map(width)
                .fold(0.0, f64::max),
        );
        self.invalidateIntrinsicContentSize();
    }

    /// Shows the additional line of a chip without repeating its name.
    pub(super) fn show_summary(&self, name: &str, summary: &str) {
        let label = &self.ivars().label;
        let name = NSString::from_str(name);
        let summary = NSString::from_str(summary);
        let text = NSString::from_str(&format!("{name}\n{summary}"));
        label.setStringValue(&text);
        let marked = NSMutableAttributedString::initWithAttributedString(
            NSMutableAttributedString::alloc(),
            &label.attributedStringValue(),
        );
        let size = label
            .font()
            .map_or_else(|| font_size(Text::Body), |font| font.pointSize());
        let title_font = NSFont::systemFontOfSize_weight(size, font_weight_scale(600));
        let subtitle_font =
            NSFont::systemFontOfSize_weight(font_size(Text::Caption), font_weight_scale(400));
        // SAFETY: both ranges are UTF-16 lengths within text and the attribute takes NSFont.
        unsafe {
            marked.addAttribute_value_range(
                objc2_app_kit::NSFontAttributeName,
                &title_font,
                NSRange::new(0, name.length()),
            );
            marked.addAttribute_value_range(
                objc2_app_kit::NSFontAttributeName,
                &subtitle_font,
                NSRange::new(name.length() + 1, summary.length()),
            );
        }
        label.setAttributedStringValue(&marked);
        let line = NSTextField::labelWithString(&summary, MainThreadMarker::from(self));
        line.setFont(Some(&subtitle_font));
        self.ivars().natural.set(
            self.ivars()
                .natural
                .get()
                .max(line.intrinsicContentSize().width),
        );
        self.invalidateIntrinsicContentSize();
    }

    /// Draws the chip with `values`: the radius and the outline of its layer and the padding
    /// around its title; a chip that is on takes the fill its node declares (`on`), the accent
    /// at a share for the core's default.
    pub(super) fn style(&self, values: &tessera_ui::toolkit::drawn::SmallValues, on: Option<Tint>) {
        let (inline, block) = (
            f64::from(values.padding_inline),
            f64::from(values.padding_block),
        );
        self.ivars().inline.set(inline);
        self.invalidateIntrinsicContentSize();
        // The constants of top, bottom, leading and trailing, in the order they were made.
        for (constraint, constant) in self
            .ivars()
            .padding
            .borrow()
            .iter()
            .zip([block, -block, inline, -inline])
        {
            constraint.setConstant(constant);
        }
        if let Some(layer) = self.layer() {
            layer.setCornerRadius(f64::from(values.radius));
            layer.setBorderWidth(f64::from(values.border_width));
        }
        self.ivars().on.set(on);
        self.paint();
    }

    /// Sets the layer's outline and fill, resolved in the chip's own appearance: a `CGColor`
    /// is fixed in the appearance it is read in, so this runs again on each theme change.
    fn paint(&self) {
        let Some(layer) = self.layer() else { return };
        let fill = match self.ivars().on.get() {
            Some(tint) => tinted(tint),
            None => system_color(tessera_ui::toolkit::names::Color::Inset),
        };
        self.effectiveAppearance()
            .performAsCurrentDrawingAppearance(&block2::RcBlock::new(|| {
                layer.setBorderColor(Some(&NSColor::separatorColor().CGColor()));
                layer.setBackgroundColor(Some(&fill.CGColor()));
            }));
    }
}

/// One key cap: the chip of the node's drawn values around `text`. Its label draws at the
/// scale the values declare (a share of the body text) on the line the core lays that text
/// on, and not on the line of the caption font the row carries: the padding makes up the
/// difference, as it does for a pill.
pub(super) fn cap(
    mtm: MainThreadMarker,
    chip: &tessera_ui::toolkit::drawn::KeycapValues,
    text: &str,
) -> (Retained<NSView>, Retained<NSTextField>) {
    let surface = NSBox::initWithFrame(NSBox::alloc(mtm), CGRect::ZERO);
    widgets::style_surface(
        &surface,
        Some(&super::helpers::system_color(chip.fill)),
        Some((
            f64::from(chip.shape.border_width),
            &NSColor::separatorColor(),
        )),
        Some(f64::from(chip.shape.radius)),
    );
    // The bottom border is the layer's own border plus this line above it: the line is a
    // sublayer drawn over the border, so it must not sit on it (the translucent separator
    // would blend twice and read darker than the border).
    let extra = chip
        .bottom_border_width
        .saturating_sub(chip.shape.border_width);
    if extra > 0 {
        let line = NSBox::new(mtm);
        line.setBoxType(NSBoxType::Custom);
        line.setBorderWidth(0.0);
        line.setFillColor(&NSColor::separatorColor());
        line.setTranslatesAutoresizingMaskIntoConstraints(false);
        surface.addSubview(&line);
        let inset = f64::from(chip.shape.radius);
        widgets::activate(&[
            line.leadingAnchor()
                .constraintEqualToAnchor_constant(&surface.leadingAnchor(), inset),
            line.trailingAnchor()
                .constraintEqualToAnchor_constant(&surface.trailingAnchor(), -inset),
            line.bottomAnchor().constraintEqualToAnchor_constant(
                &surface.bottomAnchor(),
                -f64::from(chip.shape.border_width),
            ),
            line.heightAnchor()
                .constraintEqualToConstant(f64::from(extra)),
        ]);
    }
    let key = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    // The line the core lays a cap's text on (its share of the body text, on the 1.45 line)
    // is taller than the line the font measures itself by; the padding carries the
    // difference, as `fitted` does for a pill, so the box is that line and its padding.
    let font = widgets::weighted_font(
        font_size_percent(chip.text_percent),
        chip.weight.css().into(),
    );
    let natural = (font.ascender() - font.descender() + font.leading()).ceil();
    let least = line_height_percent(chip.text_percent);
    let block = f64::from(chip.shape.padding_block) + ((least - natural) / 2.0).max(0.0);
    key.setFont(Some(&font));
    key.setTextColor(Some(&super::helpers::system_color(chip.ink)));
    widgets::pad_content(&surface, &key, f64::from(chip.shape.padding_inline), block);
    (Retained::into_super(surface), key)
}

/// A color of the drawn values that follows the appearance it is drawn in: `pick` reads it
/// from the scheme, dark or light, so a theme switch needs no rebuild.
pub(super) fn scheme_color(
    drawn: &DrawnValues,
    pick: fn(&SchemeValues) -> ColorSpec,
) -> Retained<NSColor> {
    let drawn = *drawn;
    super::helpers::dynamic_spec_color(move |dark| {
        pick(if dark { &drawn.dark } else { &drawn.light })
    })
}

/// How a pill is drawn: its lengths and text from the drawn values, its fill, outline and ink.
pub(super) struct PillLook<'a> {
    pub(super) values: &'a TagValues,
    pub(super) fill: Option<Retained<NSColor>>,
    pub(super) outline: Retained<NSColor>,
    pub(super) ink: Retained<NSColor>,
    /// The text role: the body, or the monospaced one of code.
    pub(super) role: Text,
}

/// How the badge at the end of a sidebar row is drawn (`.nav-badge`): filled with the colour of
/// its level at the share the core declares, no outline, its text in that colour.
pub(super) fn nav_badge_look(drawn: &DrawnValues, level: Level, role: Text) -> PillLook<'_> {
    let badge = &drawn.nav_badge;
    let ink = super::helpers::spec_color(ColorSpec::role(NavBadgeValues::ink(level)));
    PillLook {
        values: &badge.pill,
        fill: Some(super::helpers::spec_color(badge.fill(level))),
        outline: ink.clone(),
        ink,
        role,
    }
}

/// The badge at the end of a sidebar row, showing `text`. A decoration: the row's accessible
/// name carries the count.
pub(crate) fn nav_badge(
    mtm: MainThreadMarker,
    drawn: &DrawnValues,
    level: Level,
    text: &str,
) -> Retained<NSStackView> {
    let (stack, label) = pill(mtm, &nav_badge_look(drawn, level, Text::Body));
    label.setStringValue(&NSString::from_str(text));
    label.setAccessibilityElement(false);
    stack.setAccessibilityElement(false);
    stack
}

/// How the badge at the end of a sidebar row is drawn (`.nav-badge`): filled with the colour of
/// its level at the share the core declares, no outline, its text in that colour.
pub(super) fn nav_badge_look(drawn: &DrawnValues, level: Level, role: Text) -> PillLook<'_> {
    let badge = &drawn.nav_badge;
    let ink = super::helpers::spec_color(ColorSpec::role(NavBadgeValues::ink(level)));
    PillLook {
        values: &badge.pill,
        fill: Some(super::helpers::spec_color(badge.fill(level))),
        outline: ink.clone(),
        ink,
        role,
    }
}

/// The badge at the end of a sidebar row, showing `text`. A decoration: the row's accessible
/// name carries the count.
pub(crate) fn nav_badge(
    mtm: MainThreadMarker,
    drawn: &DrawnValues,
    level: Level,
    text: &str,
) -> Retained<NSStackView> {
    let (stack, label) = pill(mtm, &nav_badge_look(drawn, level, Text::Body));
    label.setStringValue(&NSString::from_str(text));
    label.setAccessibilityElement(false);
    stack.setAccessibilityElement(false);
    stack
}

/// The ivars of a pill's surface: the radius the core declares.
struct PillSurfaceIvars {
    radius: Cell<f64>,
}

// The surface of a pill: an `NSBox` that draws its fill, rounded as the core asks but never
// wider than the box is high, for a radius wider than that leaves the box's rounded path empty
// and the fill unpainted.
define_class!(
    // SAFETY: `NSBox` is subclassed on the main thread; the ivar is a plain number.
    #[unsafe(super(NSBox))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPillSurface"]
    #[ivars = PillSurfaceIvars]
    struct PillSurface;

    impl PillSurface {
        // The radius the core asks for is what the box is told; what it draws is what it can
        // show, for a wider one leaves the rounded path empty.
        #[unsafe(method(setCornerRadius:))]
        fn set_corner_radius(&self, radius: f64) {
            self.ivars().radius.set(radius);
            self.round();
        }

        // The box is sized before it is drawn, so the rounding follows its size.
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: CGSize) {
            // SAFETY: `NSView`'s own method, one argument.
            unsafe { let _: () = msg_send![super(self), setFrameSize: size]; }
            self.round();
        }

        // The size may change without the frame being set, so the rounding is set again.
        #[unsafe(method(layout))]
        fn layout(&self) {
            // SAFETY: `NSView`'s own method, no arguments.
            unsafe { let _: () = msg_send![super(self), layout]; }
            self.round();
        }
    }
);

impl PillSurface {
    /// A box that rounds as the core asks, within what the box can show.
    fn new(mtm: MainThreadMarker, radius: f64) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PillSurfaceIvars {
            radius: Cell::new(radius),
        });
        // SAFETY: `this` is a freshly allocated `NSBox` subclass.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        this
    }

    /// The rounding the box draws: the radius the core asks for, never wider than half the
    /// box's height, for a wider one leaves the rounded path empty and the fill unpainted.
    fn round(&self) {
        let height = self.frame().size.height;
        let fitted = self.ivars().radius.get().min(height / 2.0);
        // SAFETY: `NSBox`'s own property getter, no arguments.
        let drawn: f64 = unsafe { msg_send![super(self), cornerRadius] };
        if drawn != fitted {
            // SAFETY: `NSBox`'s own property setter, one argument.
            unsafe {
                let _: () = msg_send![super(self), setCornerRadius: fitted];
            }
        }
    }
}

/// A pill around one line of text: a stack padded by the drawn values, over a surface of their
/// radius and outline. Answers the stack, the view a parent arranges, and the label that
/// shows the node's text.
pub(super) fn pill(
    mtm: MainThreadMarker,
    look: &PillLook<'_>,
) -> (Retained<NSStackView>, Retained<NSTextField>) {
    let values = look.values;
    let stack = stack::stack(mtm, stack::Axis::Horizontal, 0.0);
    let (block, inline) = (
        f64::from(values.padding_block),
        f64::from(values.padding_inline),
    );
    stack.setEdgeInsets(NSEdgeInsets {
        top: block,
        left: inline,
        bottom: block,
        right: inline,
    });
    let surface = PillSurface::new(mtm, f64::from(values.radius));
    // The box asks for the radius the core declares and draws what it can show of it.
    let surface: Retained<NSBox> = Retained::into_super(surface);
    widgets::style_surface(
        &surface,
        look.fill.as_deref(),
        (values.border_width > 0).then(|| (f64::from(values.border_width), &*look.outline)),
        Some(f64::from(values.radius)),
    );
    surface.setTranslatesAutoresizingMaskIntoConstraints(false);
    stack.addSubview_positioned_relativeTo(&surface, NSWindowOrderingMode::Below, None);
    widgets::activate(&[
        surface
            .topAnchor()
            .constraintEqualToAnchor(&stack.topAnchor()),
        surface
            .bottomAnchor()
            .constraintEqualToAnchor(&stack.bottomAnchor()),
        surface
            .leadingAnchor()
            .constraintEqualToAnchor(&stack.leadingAnchor()),
        surface
            .trailingAnchor()
            .constraintEqualToAnchor(&stack.trailingAnchor()),
    ]);
    let label = NSTextField::labelWithString(&NSString::new(), mtm);
    let size = font_size(look.role) * f64::from(values.text_percent) / 100.0;
    let weight = font_weight_scale(values.text_weight.css().into());
    let font = if look.role == Text::Mono {
        NSFont::monospacedSystemFontOfSize_weight(size, weight)
    } else {
        NSFont::systemFontOfSize_weight(size, weight)
    };
    label.setFont(Some(&font));
    label.setTextColor(Some(&look.ink));
    label.setContentCompressionResistancePriority_forOrientation(
        NSLayoutPriorityRequired,
        NSLayoutConstraintOrientation::Horizontal,
    );
    // The label hugs its line above the pins of a taller row (750), which would otherwise
    // stretch it and the pill to the row's height, its text at the top.
    label.setContentHuggingPriority_forOrientation(
        NSLayoutPriorityRequired,
        NSLayoutConstraintOrientation::Vertical,
    );
    stack.addArrangedSubview(&label);
    // A pill is as tall and as wide as its text: a line that is taller (the name of a card
    // that wraps) neither stretches it nor wraps the text in it.
    for orientation in [
        NSLayoutConstraintOrientation::Vertical,
        NSLayoutConstraintOrientation::Horizontal,
    ] {
        stack.setHuggingPriority_forOrientation(NSLayoutPriorityRequired, orientation);
    }
    stack.setContentCompressionResistancePriority_forOrientation(
        NSLayoutPriorityRequired,
        NSLayoutConstraintOrientation::Horizontal,
    );
    (stack, label)
}

impl AppKitFactory {
    pub(super) fn realize_chip(&mut self, node: &ResolvedNode) -> AppKitPeer {
        if let Some(peer) = self.pill_peer(node) {
            return peer;
        }
        let button = ChipButton::new(self.mtm);
        // A note that describes the chip stands under it, not beside it in a horizontal line.
        if node.description.is_some() && !node.described_by.is_empty() {
            let column = stack::stack(
                self.mtm,
                stack::Axis::Vertical,
                f64::from(
                    self.table
                        .spacing(tessera_ui::toolkit::names::Spacing::Help),
                ),
            );
            column.setHuggingPriority_forOrientation(
                NSLayoutPriorityRequired,
                NSLayoutConstraintOrientation::Vertical,
            );
            let face: Retained<NSView> =
                Retained::into_super(Retained::into_super(Retained::into_super(button.clone())));
            column.addArrangedSubview(&face);
            let mut scene = self.scene.borrow_mut();
            for id in &node.described_by {
                scene.chip_notes.insert(id.clone(), node.id.clone());
            }
            scene.chip_columns.insert(node.id.clone(), column);
        }
        self.reporting(node, NodeKind::Chip, Retained::into_super(button))
    }
}
